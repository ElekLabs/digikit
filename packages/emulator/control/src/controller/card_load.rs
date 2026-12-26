//! Loading a card: the request, the worker's status and cancel, and settling what it installed.

use super::*;

/// The card build in flight with the request that waits for it.
pub(super) struct CardJob {
    pub(super) build: engine::CardBuild,
    /// The request that waits for the card (`wait`), matched through `Controller::replies`.
    pub(super) ticket: Option<Ticket>,
    /// What the UI calls the card (the chosen folder's name).
    pub(super) name: String,
    /// The folder the card is built from, and `sync`: write the firmware's changes back to it on quit.
    pub(super) dir: PathBuf,
    pub(super) sync: bool,
    pub(super) export_out: Option<PathBuf>,
}

impl Controller {
    pub(super) fn card_status(&self) -> Value {
        match &self.card_job {
            Some(job) => job.build.status(),
            None => self.card_last.clone(),
        }
    }

    pub(super) fn rpc_card_load(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let dir = PathBuf::from(p.str("dir")?);
        let name = p
            .opt_str("name")?
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                dir.file_name()
                    .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into())
            });
        let wait = p.opt_bool("wait")?.unwrap_or(true);
        let auto_no = p.opt_bool("auto_no")?.unwrap_or(true);
        let sync = p.opt_bool("sync")?.unwrap_or(false);
        let export_out = p.opt_str("export_out")?.map(PathBuf::from);
        if self.card_job.is_some() {
            return Err(self.busy(""));
        }
        let (engine, host) = self.engine_host();
        let build = engine.start_card_build(&host, &dir, auto_no)?;
        let ticket = wait.then(|| self.engine.mint_ticket());
        if let Some(ticket) = ticket {
            self.replies.insert(ticket, reply.clone());
        }
        self.card_job = Some(CardJob {
            build,
            ticket,
            name,
            dir,
            sync,
            export_out,
        });
        self.emit(EngineEvent::CardStarted);
        if wait {
            Ok(None)
        } else {
            Ok(Some(json!({"started": true})))
        }
    }

    /// Install the finished card's runtime, or report why not.
    pub(super) fn poll_card(&mut self) {
        let Some(job) = self.card_job.as_ref() else {
            return;
        };
        let Some(outcome) = job.build.poll() else {
            return;
        };
        let job = self.card_job.take().expect("card job");
        let result = outcome.and_then(|ready| {
            let report = self
                .engine
                .finish_card_build(&job.build, ready, &job.name, job.sync);
            self.settle_install();
            report
        });
        match &result {
            Ok(report) => {
                self.folder_state.clear_auto_card();
                self.card_folder = report["card"].as_str().map(|image| CardFolder {
                    image: PathBuf::from(image),
                    dir: job.dir.clone(),
                    sync: job.sync,
                    out: job.export_out.clone(),
                });
                self.card_last = report.clone();
                self.emit(EngineEvent::CardReady {
                    report: report.clone(),
                });
            }
            Err(error) => {
                self.engine.want_auto_no(false);
                self.card_last = json!({"state": "error", "message": error, "fraction": 0.0});
                self.emit(EngineEvent::CardError {
                    message: error.clone(),
                });
            }
        }
        if let Some(reply) = job.ticket.and_then(|ticket| self.replies.remove(&ticket)) {
            let _ = reply.send(match result {
                Ok(report) => Ok(self.envelope(report)),
                Err(error) => Err(RpcError::io(error)),
            });
        }
    }
}
