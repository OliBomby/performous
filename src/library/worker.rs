//! The song scanner owns its inputs and its native locale adapter. Only the
//! song handles and the persistent ID index are shared with the UI.

use super::{Progress, Reload, progress};
use crate::{catalog::SongIndex, settings::ffi::Field};
use std::io;
use std::sync::Mutex;
use std::thread::{self, JoinHandle};

pub struct Loader {
    progress: Box<Progress>,
    songs: SongIndex,
    export: Vec<u8>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

pub(crate) fn loader(songs: &SongIndex, export: &[u8]) -> Box<Loader> {
    Box::new(Loader {
        progress: progress(),
        songs: songs.clone(),
        export: export.to_vec(),
        worker: Mutex::default(),
    })
}

impl Loader {
    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    pub fn reload_configured(
        &self,
        settings: &crate::settings::Registry,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let system = settings.setting("paths/system-songs");
        let system = system.get();
        system.check_list()?;
        let user = settings.setting("paths/songs");
        let user = user.get();
        user.check_list()?;
        self.reload(&system.value.text, &user.value.text)?;
        Ok(())
    }

    pub fn reload(&self, system: &[Field], user: &[Field]) -> io::Result<()> {
        let songs = self.songs.clone();
        let export = self.export.clone();
        self.launch(system, user, move |request| {
            super::loader::run_scan(request, &songs, &export)
        })
    }

    fn launch(
        &self,
        system: &[Field],
        user: &[Field],
        scan: impl FnOnce(Reload) + Send + 'static,
    ) -> io::Result<()> {
        let mut slot = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        let request = self.progress.begin(system, user);
        if !request.accepted() {
            return Ok(());
        }
        // Never wait on an active scan while the caller owns the browser.
        // An accepted reload can only replace an already finished scan.
        if let Some(previous) = slot.take() {
            let _ = previous.join();
        }
        *slot = Some(
            thread::Builder::new()
                .name("Song loader".into())
                .spawn(move || scan(*request))?,
        );
        Ok(())
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        self.progress.cancel();
        if let Some(worker) = self
            .worker
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn dropping_the_loader_cancels_and_joins_the_only_active_scan() {
        let loader = loader(&crate::catalog::SongIndex::default(), b"");
        let (ready, started) = channel();
        let (done, finished) = channel();
        loader
            .launch(&[], &[], move |request| {
                let state = request.state.as_ref().unwrap();
                ready.send(()).unwrap();
                while state.running() {
                    std::thread::yield_now();
                }
                done.send(1).unwrap();
            })
            .unwrap();
        started.recv().unwrap();
        loader
            .launch(&[], &[], |_| panic!("concurrent reload"))
            .unwrap();
        let state = loader.progress().clone();
        drop(loader);
        assert_eq!(finished.try_recv(), Ok(1));
        assert!(!state.take_notice());
    }
}
