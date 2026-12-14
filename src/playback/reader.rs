//! Own the decoder until it finishes. Queue shutdown must wake blocked
//! producers before joining them, including readers waiting at EOF.
use super::{
    Stream, Timeline, Video,
    ffi::{Action, Codec, Packet, Request, Status},
    seek_timestamp, stream, timeline,
    video::Picture,
    video_queue,
};
use crate::textures::ffi::Raster;
use std::io;
use std::pin::Pin;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};

type DecodeResult = Result<Status, Box<dyn std::error::Error>>;

trait Sink: Send + Sync + 'static {
    const VIDEO: bool;
    fn request(&self, eof: bool) -> Request;
    fn receive(&self, codec: Pin<&mut Codec>, time: &mut Timeline) -> DecodeResult;
    fn stop(&self);
    fn end(&self) {}
}

impl Sink for Stream {
    const VIDEO: bool = false;

    fn request(&self, eof: bool) -> Request {
        self.request(eof)
    }
    fn receive(&self, codec: Pin<&mut Codec>, time: &mut Timeline) -> DecodeResult {
        Ok(codec.receive_audio(time, self)?)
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
    fn receive(&self, mut codec: Pin<&mut Codec>, time: &mut Timeline) -> DecodeResult {
        let frame = codec.as_mut().receive_video()?;
        if frame.status == Status::Ready {
            time.timestamp(frame.pts, frame.start, frame.time_base);
            if let Some(mut rgb) = self.acquire(frame.width, frame.height, time.position)? {
                codec.convert_video(&mut rgb.pixels, rgb.width * 3)?;
                self.push(rgb);
            }
        }
        Ok(frame.status)
    }
    fn stop(&self) {
        self.stop();
    }
    fn end(&self) {
        self.push(Default::default());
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
    fn start(
        filename: &[u8],
        prepare: impl FnOnce(Pin<&mut Codec>) -> Result<Box<Q>, cxx::Exception> + Send + 'static,
    ) -> io::Result<Self> {
        let filename = filename.to_vec();
        let quit = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&quit);
        let name = if Q::VIDEO { "video" } else { "audio" };
        // Audio must return the gain and duration or the open error before
        // the mixer attaches. Video still opens asynchronously in run().
        let (ready, result) = mpsc::sync_channel(1);
        let worker = thread::Builder::new().name(name.into()).spawn(move || {
            let open = || -> io::Result<_> {
                let mut codec = super::ffi::make_codec(&filename).map_err(io::Error::other)?;
                if codec.is_null() {
                    return Err(io::Error::other("Missing media decoder"));
                }
                let queue: Arc<Q> = prepare(codec.pin_mut()).map_err(io::Error::other)?.into();
                Ok((codec, queue))
            };
            match open() {
                Ok((mut codec, queue)) => {
                    if ready.send(Ok(Arc::clone(&queue))).is_ok() {
                        run(codec.pin_mut(), &*queue, &stop);
                    }
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            }
        })?;
        let startup = result
            .recv()
            .unwrap_or_else(|_| Err(io::Error::other("Decoder stopped during startup")));
        match startup {
            Ok(queue) => Ok(Self {
                queue,
                quit,
                worker: Some(worker),
            }),
            Err(error) => {
                let _ = worker.join();
                Err(error)
            }
        }
    }
}

pub struct AudioReader(Reader<Stream>);
pub struct VideoReader {
    reader: Reader<Video>,
    picture: Picture,
}

pub(super) fn audio_reader(
    filename: &[u8],
    capacity: usize,
    rate: u32,
) -> io::Result<Box<AudioReader>> {
    if capacity == 0 || rate == 0 || rate > i32::MAX as u32 {
        return Err(io::Error::other("Invalid audio buffer"));
    }
    let reader = Reader::start(filename, move |codec| {
        let info = codec.open_audio(rate)?;
        let mut samples = stream(capacity, rate);
        samples.configure(info.duration, info.gain);
        Ok(samples)
    })?;
    Ok(Box::new(AudioReader(reader)))
}

pub(super) fn video_reader(filename: &[u8], gap: f64) -> io::Result<Box<VideoReader>> {
    let reader = Reader::start(filename, move |_| Ok(video_queue(gap)))?;
    Ok(Box::new(VideoReader {
        reader,
        picture: Picture::new(),
    }))
}

impl AudioReader {
    pub fn samples(&self) -> &Stream {
        &self.0.queue
    }
}

impl VideoReader {
    pub fn frames(&self) -> &Video {
        &self.reader.queue
    }

    pub fn uploaded(&mut self, frame: Raster) {
        self.picture.timestamp = frame.timestamp;
        self.frames().recycle(frame.pixels);
    }

    pub fn opacity(&mut self, time: f64) -> f32 {
        self.picture.opacity(&self.reader.queue, time)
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
                Ok(Status::End) => eof = true,
                Ok(_) => time.errors = 0,
                Err(error) => {
                    let _ = codec.report(&error.to_string());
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
) -> DecodeResult {
    while !quit.load(Ordering::Relaxed) {
        let packet = codec.as_mut().read_packet(time)?;
        match packet {
            // Drain the pictures whose AVI timestamps are still pending.
            // Other streams retain the desktop player's EOF marker and fade.
            Packet::End if Q::VIDEO && time.pending_avi() => {}
            Packet::End => {
                out.end();
                return Ok(Status::End);
            }
            Packet::Keyframe => {
                time.accept_packet(true);
            }
            Packet::Predictive if time.accept_packet(false) => {}
            _ => continue,
        }
        let mut retry = false;
        loop {
            let status = codec.as_mut().send_packet(retry, packet == Packet::End)?;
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
                return Ok(if packet == Packet::End {
                    Status::End
                } else {
                    Status::Ready
                });
            }
            retry = true;
        }
    }
    Ok(Status::Ready)
}
