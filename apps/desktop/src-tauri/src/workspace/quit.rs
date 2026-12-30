//! The quit: the page decides. A request to close the window (the frame's close button on Windows and Linux, the red button on macOS)
//! or to quit the app (the host's own Quit item and Cmd+Q in the macOS menu, `native_menu`; an `ExitRequested` with no code, which the
//! last window's end raises) is held back and sent to the page as an event. macOS's own `terminate:` (Quit in the Dock, logout,
//! shutdown) does not ask: it raises only `RunEvent::Exit`, where the exit fallback runs. The page answers
//! at once that it is handling it (`workspace_quit_ack`); then it may ask the user, save, and finally calls `workspace_quit` to quit or
//! to stay. A page that does not acknowledge within the deadline is not there: the quit goes on, and the exit fallback
//! (`Tracked::checkpoint`) keeps the tracked document. It keeps nothing when the page approved the quit (`page_decided`): the page kept
//! what was to be kept, or the user discarded. A page that quits without having read a mounted card (it boots, or another owner holds
//! the emulator) does not approve: it takes `workspace_quit_fallback`, so the exit fallback keeps the card. The page cannot hold the quit forever: it resets the state when it starts
//! (`workspace_quit_listen`, a reload forgets its question), a close or quit while it decides asks it again (it must acknowledge within
//! the deadline or the fallback runs), `workspace_quit_cancel` is the user's Cancel. A decision or quit that fails takes `workspace_quit_fallback` at once: the exit fallback
//! keeps the tracked document and the app exits, so a page that always fails cannot trap the user.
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
    /// The quit may go on.
    Approved(Approval),
}

/// Who let the quit go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Approval {
    /// The page's decision: it kept what was to be kept.
    Page,
    /// The page did not answer, failed, or could not read the card: the exit fallback keeps the workspace.
    Fallback,
}

/// What a request for a quit does now.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Request {
    /// Let the quit go on.
    Allow,
    /// Hold it back and send the page the event; the deadline for its acknowledgement starts (`id`).
    Ask(u64),
    /// Hold it back: the page has been asked and the deadline of its acknowledgement runs.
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
            Phase::Approved(_) => Request::Allow,
            Phase::Asked { acked: false, .. } => Request::Wait,
            // the page decides, or a page that reloaded forgot: ask again (it brings the question forward) and start a new deadline
            Phase::Asked { acked: true, .. } | Phase::Idle => {
                state.1 += 1;
                let id = state.1;
                state.0 = Phase::Asked { id, acked: false };
                Request::Ask(id)
            }
        }
    }

    /// The page started and listens: a question it was asked before is forgotten (a reload), so it is asked again by the next request.
    pub(super) fn listen(&self) {
        if let Ok(mut state) = self.state.lock()
            && matches!(state.0, Phase::Asked { .. })
        {
            state.0 = Phase::Idle;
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
                state.0 = Phase::Approved(Approval::Fallback);
                true
            }
            _ => false,
        }
    }

    /// The page's decision: quit (true) or stay. Whether to quit now.
    pub(super) fn answer(&self, quit: bool) -> bool {
        self.settle(if quit {
            Phase::Approved(Approval::Page)
        } else {
            Phase::Idle
        });
        quit
    }

    /// The page leaves the keeping to the exit fallback (its decision failed, or it could not read the card): the quit goes on at once.
    /// Whether to exit now.
    pub(super) fn fail(&self) -> bool {
        self.settle(Phase::Approved(Approval::Fallback));
        true
    }

    fn settle(&self, phase: Phase) {
        if let Ok(mut state) = self.state.lock() {
            state.0 = phase;
        }
    }

    /// Whether the page decided the quit that goes on: the exit fallback then has nothing to keep.
    pub(super) fn page_decided(&self) -> bool {
        self.state
            .lock()
            .is_ok_and(|state| state.0 == Phase::Approved(Approval::Page))
    }

    /// A close or quit request came in: true when it may go on, false when it is held back for the page.
    pub(crate) fn allows(&self, app: &AppHandle) -> bool {
        match self.request() {
            Request::Allow => true,
            Request::Wait => false,
            Request::Ask(id) => {
                // a window behind others or minimized shows its question
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
                if app.emit(EVENT, ()).is_err() {
                    self.fail();
                    return true;
                }
                let app = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(ACK_DEADLINE);
                    if app.state::<Quit>().expired(id) {
                        log::warn!(target: "workspace", "the page did not answer the quit request");
                        app.exit(0);
                    }
                });
                false
            }
        }
    }

    /// The host's own Quit: exit now, or ask the page first (`allows`).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS menu has the item
    pub(crate) fn exit_when_allowed(&self, app: &AppHandle) {
        if self.allows(app) {
            app.exit(0);
        }
    }
}

/// The page is handling the quit request (it may now ask the user for as long as it takes).
#[tauri::command]
pub(crate) async fn workspace_quit_ack(quit: State<'_, Quit>) -> Result<(), String> {
    quit.ack();
    Ok(())
}

/// The page started: it listens for the quit request and knows of none that is open.
#[tauri::command]
pub(crate) async fn workspace_quit_listen(quit: State<'_, Quit>) -> Result<(), String> {
    quit.listen();
    Ok(())
}

/// The user stays (Cancel): the request is over.
#[tauri::command]
pub(crate) async fn workspace_quit_cancel(quit: State<'_, Quit>) -> Result<(), String> {
    quit.answer(false);
    Ok(())
}

/// The page's decision or quit failed, or it could not read the card it was to keep: exit now; the exit fallback
/// (`Tracked::checkpoint`) keeps the tracked document and the card.
#[tauri::command]
pub(crate) async fn workspace_quit_fallback(
    app: AppHandle,
    quit: State<'_, Quit>,
) -> Result<(), String> {
    if quit.fail() {
        app.exit(0);
    }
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
