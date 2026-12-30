//! The host's handle on a running controller thread, and the call that starts it.

use super::*;

/// A cloneable way to talk to a running controller.
#[derive(Clone)]
pub struct Handle {
    sender: mpsc::Sender<Command>,
    pub(super) events: Events,
    /// Set by the controller while a job (a step run, a card or a patched boot) is running.
    pub(super) working: Arc<AtomicBool>,
}

impl Handle {
    pub fn sender(&self) -> &mpsc::Sender<Command> {
        &self.sender
    }
    pub fn events(&self) -> &Events {
        &self.events
    }
    /// Whether a job is running now. A long job asks nothing of its clients, so this counts as activity for `--idle-exit`.
    pub fn working(&self) -> bool {
        self.working.load(Ordering::Relaxed)
    }
    /// Run one protocol method and wait for its result. A job method
    /// (`step`, `run_until`, a cold-boot `firmware.load`) answers when it ends.
    pub fn call(&self, method: &str, params: Value) -> RpcResult {
        self.call_within(method, params, None)
    }

    /// `call`, giving up after `limit` of wall time with a `TIMEOUT` error. The method keeps running in the controller: a caller that
    /// gives up on a job method cancels it (`job.cancel`).
    pub fn call_within(&self, method: &str, params: Value, limit: Option<Duration>) -> RpcResult {
        let (reply, response) = mpsc::channel();
        self.sender
            .send(Command::Rpc {
                method: method.to_string(),
                params,
                reply,
            })
            .map_err(|_| RpcError::io("emulator controller stopped"))?;
        let dropped = || RpcError::io("emulator controller dropped the reply");
        match limit {
            None => response.recv().map_err(|_| dropped())?,
            Some(limit) => match response.recv_timeout(limit) {
                Ok(result) => result,
                Err(mpsc::RecvTimeoutError::Timeout) => Err(RpcError::new(
                    code::TIMEOUT,
                    format!("{method} did not finish within {} s", limit.as_secs()),
                )),
                Err(mpsc::RecvTimeoutError::Disconnected) => Err(dropped()),
            },
        }
    }
}

/// Start the controller thread.
pub fn spawn(config: Config) -> (Handle, thread::JoinHandle<()>) {
    let (sender, receiver) = mpsc::channel();
    let events = config.events.clone();
    let working = Arc::new(AtomicBool::new(false));
    let shared = Arc::clone(&working);
    let join = thread::Builder::new()
        .name("digi-controller".into())
        .spawn(move || {
            let mut controller = Controller::new(receiver, config);
            controller.working = shared;
            controller.run();
        })
        .expect("spawn controller thread");
    (
        Handle {
            sender,
            events,
            working,
        },
        join,
    )
}

#[cfg(test)]
mod tests;
