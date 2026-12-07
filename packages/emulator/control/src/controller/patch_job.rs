//! A patched main booted on a worker thread: answering the request when the worker has reported.

use super::*;
use crate::engine::PatchPoll;

impl Controller {
    /// Install the finished coupled cold boot, or report why not.
    pub(super) fn poll_patch(&mut self) {
        let polled = {
            let (engine, mut host) = self.engine_host();
            engine.poll_patch(&mut host)
        };
        match polled {
            PatchPoll::Nothing => {}
            PatchPoll::Continued { from, to } => {
                if let Some(reply) = self.replies.remove(&from) {
                    self.replies.insert(to, reply);
                }
            }
            PatchPoll::Finished {
                ticket,
                result,
                job_done,
            } => {
                if let Some(reply) = self.replies.remove(&ticket) {
                    let _ = reply.send(
                        result
                            .map(|report| self.envelope(report))
                            .map_err(RpcError::from),
                    );
                }
                if let Some(done) = job_done {
                    self.answer(done);
                }
            }
        }
    }
}
