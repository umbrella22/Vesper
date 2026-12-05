//! Opens one libmpv source off the event loop. Each launch owns its result slot.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use player_host_desktop::{MpvWindowVideo, open_mpv_window_runtime};
use player_runtime::PlayerRuntimeBootstrap;

pub(super) struct SourceVideo {
    pub generation: u64,
    pub output: MpvWindowVideo,
    pub signal: SyncSender<()>,
    pub ready: Receiver<()>,
}

pub(super) struct PreparedLaunch {
    pub bootstrap: PlayerRuntimeBootstrap,
    pub video: SourceVideo,
    pub elapsed: Duration,
}

struct PendingLaunch {
    cancelled: Arc<AtomicBool>,
    receiver: Receiver<Result<PreparedLaunch>>,
}

impl Drop for PendingLaunch {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

#[derive(Default)]
pub(super) struct SourceLaunch {
    generation: u64,
    pending: Option<PendingLaunch>,
}

impl SourceLaunch {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    fn begin(&mut self) -> (SyncSender<Result<PreparedLaunch>>, Arc<AtomicBool>) {
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        self.generation = self.generation.wrapping_add(1);
        self.pending = Some(PendingLaunch {
            cancelled: cancelled.clone(),
            receiver,
        });
        (sender, cancelled)
    }

    pub fn open(&mut self, source: String, wakeup: flume::Sender<()>) -> Result<()> {
        let (sender, cancelled) = self.begin();
        let generation = self.generation;
        let worker = thread::Builder::new()
            .name("desktop-source-open".into())
            .spawn(move || {
                let started = Instant::now();
                let (signal, ready) = mpsc::sync_channel(1);
                let frames_ready = signal.clone();
                let opened = open_mpv_window_runtime(&source, &cancelled, move || {
                    let _ = frames_ready.try_send(());
                })
                .map(|(bootstrap, output)| PreparedLaunch {
                    bootstrap,
                    video: SourceVideo {
                        generation,
                        output,
                        signal,
                        ready,
                    },
                    elapsed: started.elapsed(),
                });
                if sender.send(opened).is_ok() {
                    let _ = wakeup.try_send(());
                }
            });
        if let Err(error) = worker {
            self.pending = None;
            return Err(error).context("start desktop source worker");
        }
        Ok(())
    }

    pub fn take_result(&mut self) -> Option<Result<PreparedLaunch>> {
        let result = match self.pending.as_ref()?.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(anyhow!("libmpv source worker disconnected")),
        };
        self.pending = None;
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_a_source_discards_its_queued_result_and_closing_cancels_the_worker() {
        let mut launches = SourceLaunch::default();
        let (old, first) = launches.begin();
        let generation = launches.generation();
        assert!(old.send(Err(anyhow!("old source"))).is_ok());
        let (current, second) = launches.begin();
        assert_ne!(launches.generation(), generation);
        assert!(first.load(Ordering::Acquire));
        assert!(old.send(Err(anyhow!("stale source"))).is_err());
        assert!(launches.take_result().is_none());
        assert!(!second.load(Ordering::Acquire));
        drop(launches);
        assert!(second.load(Ordering::Acquire));
        assert!(current.send(Err(anyhow!("closed"))).is_err());
    }
}
