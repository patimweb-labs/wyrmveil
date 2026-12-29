use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Instant;
use wyrmveil_session::{Button, Input, Mods};

/// Moves the real mouse and presses the real keys. Called from one thread.
pub trait Hands: Send {
    fn act(&mut self, input: &Input) -> anyhow::Result<()>;
}
/// Lives exactly as long as one permission.
pub(crate) struct Worker {
    queue: SyncSender<Input>,
    live: Arc<AtomicBool>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.live.store(false, Ordering::SeqCst)
    }
}
impl Worker {
    pub fn start(hands: Box<dyn Hands>, end: Instant) -> Self {
        let (queue, rest) = sync_channel(256);
        let live = Arc::new(AtomicBool::new(true));
        let on = live.clone();
        std::thread::spawn(move || work(hands, &rest, &on, end));
        Self { queue, live }
    }
    /// False if the hands do not work, or not fast enough.
    pub fn give(&self, input: Input) -> bool {
        self.queue.try_send(input).is_ok()
    }
}
fn work(mut hands: Box<dyn Hands>, rest: &Receiver<Input>, live: &AtomicBool, end: Instant) {
    // Held buttons and where the mouse was last.
    let (mut held, mut at): (Vec<Button>, _) = (vec![], (0, 0));
    let mut next = None;
    while let Some(i) = next.take().or_else(|| rest.recv().ok()) {
        if Instant::now() >= end || !live.load(Ordering::SeqCst) {
            break;
        }
        match &i {
            Input::Move { x, y } => {
                next = rest.try_recv().ok();
                // Only the newest place matters.
                if matches!(next, Some(Input::Move { .. })) {
                    continue;
                }
                at = (*x, *y);
            }
            Input::Button {
                x, y, button, down, ..
            } => {
                at = (*x, *y);
                held.retain(|b| b != button);
                if *down {
                    held.push(*button)
                }
            }
            _ => (),
        }
        if hands.act(&i).is_err() {
            break;
        }
    }
    for button in held {
        let _ = hands.act(&Input::Button {
            x: at.0,
            y: at.1,
            button,
            down: false,
            mods: Mods::default(),
        });
    }
}
