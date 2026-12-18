mod encode;
mod target;
pub(super) mod uia;
mod worker;
pub(super) use target::legacy_running;
use target::{Owned, class, process};
mod edit;
pub(super) mod guard;
use super::SharedEngine;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
pub(super) fn app_name(pid: u32) -> Option<String> {
    process(pid).0
}
fn feedback(shared: &SharedEngine, action: switcher::engine::Action) {
    if shared.current().settings.beep {
        let sounds = *shared.sounds.lock().expect("sound lock poisoned");
        sounds.notify(action);
    }
}
const STOP: u64 = u64::MAX;
pub(super) struct Session {
    requests: std::sync::mpsc::SyncSender<uia::Request>,
    epoch: Arc<AtomicU64>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Session {
    pub fn open(shared: Arc<SharedEngine>) -> std::io::Result<Self> {
        let epoch = Arc::new(AtomicU64::new(1));
        let state = epoch.clone();
        let (requests, receiver) = std::sync::mpsc::sync_channel(1);

        let worker = std::thread::Builder::new()
            .name("windows-edit".into())
            .spawn(move || {
                // The window observes worker termination and disables correction on failure.
                let _ = edit::run(
                    || uia::start(state.clone(), shared.clone(), receiver),
                    || {
                        let n = state.load(Ordering::Acquire);
                        (n != STOP).then_some(n)
                    },
                    |app, classes| shared.current().settings.allows_target(app, classes),
                    |app, word| {
                        shared
                            .current()
                            .decide_context_with_caps(app, word, uia::caps_lock())
                    },
                    |action| feedback(&shared, action),
                    || shared.current().settings.toggle_hotkey_if_ignored,
                );
            })?;
        Ok(Self {
            requests,
            epoch,
            worker: Some(worker),
        })
    }
    pub fn manual(&self, key: u16) {
        let epoch = self.epoch.load(Ordering::Acquire);
        if epoch.is_multiple_of(2)
            && let Some(request) = uia::Request::new(epoch, key)
        {
            let _ = self.requests.try_send(request);
        }
    }
    pub fn update(&self, enabled: bool) {
        let next = (self.epoch.load(Ordering::Relaxed).wrapping_add(2) & !1) | u64::from(!enabled);
        self.epoch.store(next, Ordering::Release);
    }
    pub fn finished(&self) -> bool {
        self.worker.as_ref().is_none_or(|w| w.is_finished())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.epoch.store(STOP, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
