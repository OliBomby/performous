//! A preview owns one snapshot of its background stem. Build the detector on
//! the analysis thread. The mixer hands off samples without waiting for it.
use super::{Preview, Stream, ffi};
use crate::logging::{
    self,
    ffi::{Level, System},
};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
    thread::{self, JoinHandle},
};

const HOP: usize = 768;

fn report(error: impl std::fmt::Display) {
    logging::record(
        System::AUDIO,
        Level::Warning,
        format!("Preview analysis failed: {error}").as_bytes(),
    );
}

impl Preview {
    fn analyze(
        &self,
        rate: u32,
        mut pcm: Vec<f32>,
        cancel: &AtomicBool,
    ) -> Result<(), cxx::Exception> {
        let mut tempo = ffi::make_tempo(rate, HOP as u32)?;
        let Some(mut tempo) = tempo.as_mut() else {
            return Ok(());
        };
        let mut detected = Vec::new();
        let mut first_period = 0.;
        for block in pcm.as_chunks_mut::<HOP>().0 {
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            let beat = tempo.as_mut().detect(block)?;
            if beat.hit {
                if detected.is_empty() {
                    first_period = beat.period;
                }
                detected.push(beat.time);
            }
        }
        self.publish(&detected, first_period);
        Ok(())
    }
}

pub(super) struct Detector {
    pending: Option<(SyncSender<Vec<f32>>, Vec<f32>)>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Detector {
    pub(super) fn for_preview(preview: &Preview, rate: u32, size: usize) -> Option<Self> {
        let timeline = preview.clone();
        Self::start(size, move |pcm, stop| {
            if let Err(e) = timeline.analyze(rate, pcm, stop) {
                report(e);
            }
        })
        .map_err(report)
        .ok()
    }

    fn start(
        size: usize,
        analyze: impl FnOnce(Vec<f32>, &AtomicBool) + Send + 'static,
    ) -> io::Result<Self> {
        let (send, receive) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&stop);
        let worker = thread::Builder::new().name("tempo".into()).spawn(move || {
            if let Ok(pcm) = receive.recv()
                && !cancel.load(Ordering::Relaxed)
            {
                analyze(pcm, &cancel);
            }
        })?;
        Ok(Self {
            pending: Some((send, vec![0.; size])),
            stop,
            worker: Some(worker),
        })
    }

    pub(super) fn submit(&mut self, stream: &Stream, volume: f32) {
        // A later stem may still be loading when the queue polls this one
        // again. Never analyze the same preview twice.
        if let Some((send, mut pcm)) = self.pending.take() {
            stream.preview(&mut pcm, volume);
            let _ = send.try_send(pcm);
        }
    }
}

impl Drop for Detector {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.pending.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::stream;
    use std::{sync::mpsc, thread, time::Duration};

    #[test]
    fn detector_receives_only_one_complete_snapshot_on_its_own_thread() {
        let audio = stream(8, 48000);
        audio.write(&[12000, 3000, -9000, 0, 5000, 7500], 0);
        let mut reference = vec![0.; 4];
        audio.preview(&mut reference, 0.5);
        let (send, receive) = mpsc::channel();
        let mut detector = Detector::start(4, move |pcm, _| {
            send.send((pcm, thread::current().id())).unwrap();
        })
        .unwrap();
        detector.submit(&audio, 0.5);
        detector.submit(&audio, 0.1);
        let (snapshot, worker) = receive.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_ne!(thread::current().id(), worker);
        assert_eq!(snapshot, reference);
        drop(detector);
        assert!(receive.try_recv().is_err());
    }

    #[test]
    fn replacing_an_unstarted_preview_does_not_run_analysis() {
        let (send, receive) = mpsc::channel();
        let detector = Detector::start(4, move |_, _| {
            let _ = send.send(());
        })
        .unwrap();
        drop(detector);
        assert_eq!(receive.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }
}
