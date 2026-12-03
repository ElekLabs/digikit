//! The quit: the page decides. A request to close the window (the frame's close button on Windows and Linux, the red button on macOS)
//! or to quit the app (Cmd+Q on macOS, an `ExitRequested` with no code) is held back and sent to the page as an event. The page answers
//! at once that it is handling it (`workspace_quit_ack`); then it may ask the user, save, and finally calls `workspace_quit` to quit or
//! to stay. A page that does not acknowledge within the deadline is not there: the quit goes on, and the exit fallback
//! (`Tracked::checkpoint`) keeps the tracked document.
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};

/// The event the page listens for.
pub(crate) const EVENT: &str = "workbench-quit-requested";

/// How long the page has to say it is handling a quit request.
const ACK_DEADLINE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    /// Sent to the page, `id` names this request; `acked` once the page said it is handling it.
    Asked {
        id: u64,
        acked: bool,
    },
    /// The quit may go on (the page said so, or did not answer).
    Approved,
}

/// What a request for a quit does now.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Request {
    /// Let the quit go on.
    Allow,
    /// Hold it back and send the page the event; the deadline for its acknowledgement starts (`id`).
    Ask(u64),
    /// Hold it back: the page has been asked already.
    Wait,
}

#[derive(Debug)]
pub(crate) struct Quit {
    state: Mutex<(Phase, u64)>,
}

impl Default for Quit {
    fn default() -> Self {
        Self {
            state: Mutex::new((Phase::Idle, 0)),
        }
    }
}

impl Quit {
    pub(super) fn request(&self) -> Request {
        let Ok(mut state) = self.state.lock() else {
            return Request::Allow;
        };
        match state.0 {
            Phase::Approved => Request::Allow,
            Phase::Asked { .. } => Request::Wait,
            Phase::Idle => {
                state.1 += 1;
                let id = state.1;
                state.0 = Phase::Asked { id, acked: false };
                Request::Ask(id)
            }
        }
    }

    /// The page is handling the request.
    pub(super) fn ack(&self) {
        if let Ok(mut state) = self.state.lock()
            && let Phase::Asked { id, .. } = state.0
        {
            state.0 = Phase::Asked { id, acked: true };
        }
    }

    /// The deadline of request `id` passed: whether the page never acknowledged it (then the quit goes on).
    pub(super) fn expired(&self, id: u64) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return true;
        };
        match state.0 {
            Phase::Asked {
                id: asked,
                acked: false,
            } if asked == id => {
                state.0 = Phase::Approved;
                true
            }
            _ => false,
        }
    }

    /// The page's decision: quit (true) or stay. Whether to quit now.
    pub(super) fn answer(&self, quit: bool) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return quit;
        };
        state.0 = if quit { Phase::Approved } else { Phase::Idle };
        quit
    }

    /// A close or quit request came in: true when it may go on, false when it is held back for the page.
    pub(crate) fn allows(&self, app: &AppHandle) -> bool {
        match self.request() {
            Request::Allow => true,
            Request::Wait => false,
            Request::Ask(id) => {
                if app.emit(EVENT, ()).is_err() {
                    self.answer(true);
                    return true;
                }
                let app = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(ACK_DEADLINE);
                    if app.state::<Quit>().expired(id) {
                        eprintln!("workspace: the page did not answer the quit request");
                        app.exit(0);
                    }
                });
                false
            }
        }
    }
}

/// The page is handling the quit request (it may now ask the user for as long as it takes).
#[tauri::command]
pub(crate) async fn workspace_quit_ack(quit: State<'_, Quit>) -> Result<(), String> {
    quit.ack();
    Ok(())
}

/// The page's decision on the quit request: quit now, or stay.
#[tauri::command]
pub(crate) async fn workspace_quit(
    app: AppHandle,
    quit: State<'_, Quit>,
    confirm: bool,
) -> Result<(), String> {
    if quit.answer(confirm) {
        app.exit(0);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
