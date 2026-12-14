//! Own the decoder until it finishes. Queue shutdown must wake blocked
//! producers before joining them, including readers waiting at EOF.
use super::{
    Stream, Video,
    ffi::{Action, Codec, Packet, Request, Status, Timeline, VideoFrame},
    seek_timestamp, stream, timeline, video_queue,
};
use cxx::UniquePtr;
use std::io;
use std::pin::Pin;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};

// SAFETY: game/codec.hh requires an exclusively owned decoder with no
// borrowed callbacks or thread-affine resources. FFmpeg owns every file,
// codec and conversion context. The unique pointer moves to one thread,
// which performs all further access and destruction. Codec is not Sync.
#[allow(unsafe_code)]
unsafe impl Send for Codec {}

trait Sink: Send + Sync + 'static {
    const VIDEO: bool;
    fn request(&self, eof: bool) -> Request;
    fn receive(
        &self,
        codec: Pin<&mut Codec>,
        time: &mut Timeline,
    ) -> Result<Status, cxx::Exception>;
    fn stop(&self);
    fn end(&self) {}
}

impl Sink for Stream {
    const VIDEO: bool = false;

    fn request(&self, eof: bool) -> Request {
        self.request(eof)
    }
    fn receive(
        &self,
        codec: Pin<&mut Codec>,
        time: &mut Timeline,
    ) -> Result<Status, cxx::Exception> {
        codec.receive_audio(time, self)
    }
    fn stop(&self) {
        self.stop();
    }
}

impl Sink for Video {
    const VIDEO: bool = true;

    fn request(&self, eof: bool) -> Request {
        self.request(eof)
    }
    fn receive(
        &self,
        codec: Pin<&mut Codec>,
        time: &mut Timeline,
    ) -> Result<Status, cxx::Exception> {
        codec.receive_video(time, self)
    }
    fn stop(&self) {
        self.stop();
    }
    fn end(&self) {
        self.push(VideoFrame::default());
    }
}

struct Reader<Q: Sink> {
    queue: Arc<Q>,
    quit: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl<Q: Sink> Drop for Reader<Q> {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
        self.queue.stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl<Q: Sink> Reader<Q> {
    fn start(queue: Box<Q>, mut codec: UniquePtr<Codec>) -> io::Result<Self> {
        if codec.is_null() {
            return Err(io::Error::other("Missing media decoder"));
        }
        let queue: Arc<Q> = queue.into();
        let quit = Arc::new(AtomicBool::new(false));
        let out = Arc::clone(&queue);
        let stop = Arc::clone(&quit);
        let name = if Q::VIDEO { "video" } else { "audio" };
        let worker = thread::Builder::new().name(name.into()).spawn(move || {
            run(codec.pin_mut(), &*out, &stop);
        })?;
        Ok(Self {
            queue,
            quit,
            worker: Some(worker),
        })
    }
}

pub struct AudioReader(Reader<Stream>);
pub struct VideoReader(Reader<Video>);

pub(super) fn audio_reader(
    codec: UniquePtr<Codec>,
    capacity: usize,
    rate: u32,
    duration: f64,
    gain: f32,
) -> io::Result<Box<AudioReader>> {
    if capacity == 0 || rate == 0 {
        return Err(io::Error::other("Invalid audio buffer"));
    }
    let mut samples = stream(capacity, rate);
    samples.configure(duration, gain);
    Ok(Box::new(AudioReader(Reader::start(samples, codec)?)))
}

pub(super) fn video_reader(codec: UniquePtr<Codec>, gap: f64) -> io::Result<Box<VideoReader>> {
    Ok(Box::new(VideoReader(Reader::start(
        video_queue(gap),
        codec,
    )?)))
}

impl AudioReader {
    pub fn samples(&self) -> &Stream {
        &self.0.queue
    }
}

impl VideoReader {
    pub fn frames(&self) -> &Video {
        &self.0.queue
    }
}

fn run<Q: Sink>(mut codec: Pin<&mut Codec>, out: &Q, quit: &AtomicBool) {
    if Q::VIDEO
        && let Err(error) = codec.as_mut().open_video()
    {
        let _ = codec.report(error.what());
        return;
    }
    let mut time = timeline();
    let mut eof = false;
    while !quit.load(Ordering::Relaxed) {
        let request = out.request(eof);
        eof = false;
        match request.action {
            Action::Seek => {
                let result = seek_timestamp(request.seconds)
                    .map_err(str::to_owned)
                    .and_then(|ts| codec.as_mut().seek(ts).map_err(|e| e.to_string()));
                match result {
                    Ok(transport) => {
                        time.after_seek(Q::VIDEO, if transport { "mpegts" } else { "" });
                        if !Q::VIDEO {
                            time.errors = 0;
                        }
                    }
                    Err(error) => {
                        let _ = codec.report(&error);
                        if Q::VIDEO {
                            return;
                        }
                        eof = time.failed(true);
                    }
                }
            }
            Action::Decode => match decode(codec.as_mut(), out, &mut time, quit) {
                Ok(Status::End) => {
                    out.end();
                    eof = true;
                }
                Ok(_) => time.errors = 0,
                Err(error) => {
                    let _ = codec.report(error.what());
                    eof = time.failed(false);
                    if eof && Q::VIDEO {
                        let _ = codec.report("Terminating due to multiple errors.");
                        return;
                    }
                }
            },
            _ => return,
        }
    }
}

fn decode<Q: Sink>(
    mut codec: Pin<&mut Codec>,
    out: &Q,
    time: &mut Timeline,
    quit: &AtomicBool,
) -> Result<Status, cxx::Exception> {
    while !quit.load(Ordering::Relaxed) {
        match codec.as_mut().read_packet()? {
            Packet::End => return Ok(Status::End),
            Packet::Keyframe => {
                time.accept_packet(true);
            }
            Packet::Predictive if time.accept_packet(false) => {}
            _ => continue,
        }
        let mut retry = false;
        loop {
            let status = codec.as_mut().send_packet(retry)?;
            if status == Status::End {
                return Ok(Status::End);
            }
            // EAGAIN means the same packet must be sent again after
            // draining all available frames from the codec.
            while !quit.load(Ordering::Relaxed) {
                match out.receive(codec.as_mut(), time)? {
                    Status::End => return Ok(Status::End),
                    Status::Ready => continue,
                    _ => break,
                }
            }
            if status != Status::Again || retry || quit.load(Ordering::Relaxed) {
                return Ok(Status::Ready);
            }
            retry = true;
        }
    }
    Ok(Status::Ready)
}
