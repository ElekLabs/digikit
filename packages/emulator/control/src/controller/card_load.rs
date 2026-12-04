//! Loading a card: the worker job, its status and cancel, and installing what it built.

use super::*;

impl Controller {
    pub(super) fn card_status(&self) -> Value {
        match &self.card_job {
            Some(job) => {
                let mut status = job.status.lock().map(|s| s.clone()).unwrap_or(Value::Null);
                status["wall_seconds"] = job.started.elapsed().as_secs_f64().into();
                status
            }
            None => self.card_last.clone(),
        }
    }

    /// Stop a running card job; whether there was one.
    pub(super) fn cancel_card(&mut self) -> bool {
        let Some(job) = self.card_job.take() else {
            return false;
        };
        job.cancel.store(true, Ordering::Relaxed);
        if let Some(reply) = job.reply {
            let _ = reply.send(Err(RpcError::new(code::CANCELLED, "card load cancelled")));
        }
        self.card_last = json!({"state": "idle", "message": "Card load cancelled"});
        true
    }

    // split: phase 3
    pub(super) fn rpc_card_load(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        if self
            .engine
            .loaded
            .as_ref()
            .and_then(|l| l.card.as_deref())
            .is_some_and(|image| cards::private_card(image).is_some())
        {
            return Err(RpcError::bad_params(
                "this session has a private card; close it before loading another card",
            ));
        }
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
        if self.engine.job.is_some() || self.card_job.is_some() || self.patch_job.is_some() {
            return Err(self.busy(""));
        }
        let loaded = self
            .engine
            .loaded
            .as_ref()
            .ok_or_else(RpcError::no_firmware)?;
        let syx = loaded
            .base
            .clone()
            .unwrap_or_else(|| loaded.current.clone());
        plusdrive_format::Dt2Seed::from_syx(&syx).map_err(|e| {
            RpcError::new(
                code::FIRMWARE_REJECTED,
                format!("not a DT2 1.16 firmware: {e}"),
            )
        })?;
        let status = Arc::new(Mutex::new(
            json!({"state": "working", "phase": "scanning", "fraction": 0.0}),
        ));
        let cancel = Arc::new(AtomicBool::new(false));
        let (done_tx, done) = mpsc::channel();
        let (worker_status, worker_cancel) = (status.clone(), cancel.clone());
        let (worker_syx, run_dir, audio) = (syx.clone(), self.run_dir.clone(), self.audio.clone());
        let source_dir = dir.clone();
        thread::Builder::new()
            .name("digi-card".into())
            .spawn(move || {
                let result = run_card_job(
                    worker_syx,
                    dir,
                    run_dir,
                    audio,
                    &worker_status,
                    &worker_cancel,
                );
                let _ = done_tx.send(result);
            })
            .map_err(|e| RpcError::io(format!("card thread: {e}")))?;
        self.engine.auto_no = auto_no;
        self.card_job = Some(CardJob {
            status,
            done,
            cancel,
            reply: wait.then(|| reply.clone()),
            started: Instant::now(),
            syx,
            name,
            dir: source_dir,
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
        let outcome = match job.done.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("card worker stopped".into()),
        };
        let job = self.card_job.take().expect("card job");
        let seconds = job.started.elapsed().as_secs_f64();
        let result = outcome
            .and_then(|ready| self.install_card(&job.syx, &job.name, ready, seconds, job.sync));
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
                self.engine.auto_no = false;
                self.card_last = json!({"state": "error", "message": error, "fraction": 0.0});
                self.emit(EngineEvent::CardError {
                    message: error.clone(),
                });
            }
        }
        if let Some(reply) = job.reply {
            let _ = reply.send(match result {
                Ok(report) => Ok(self.envelope(report)),
                Err(error) => Err(RpcError::io(error)),
            });
        }
    }

    fn install_card(
        &mut self,
        syx: &[u8],
        name: &str,
        ready: CardReady,
        seconds: f64,
        sync: bool,
    ) -> Result<Value, String> {
        let mut audio = self.audio.clone();
        if let (Some(audio), Some((snapshot, dsp))) = (audio.as_mut(), ready.ready.as_ref()) {
            audio.snapshot = snapshot.clone();
            audio.state = dsp.clone();
        }
        let (runtime, error) = runtime_from(
            syx,
            Some(ready.paths.image.clone()),
            audio.as_ref(),
            self.engine.pacing.playback(),
            sync,
        )?;
        let has_audio = runtime.has_audio();
        if let Some(loaded) = self.engine.loaded.as_mut() {
            loaded.card = Some(ready.paths.image.clone());
        }
        self.audio = audio;
        self.install(runtime, error);
        // The webview's pump never sees the restore; hand it the first frame.
        if let Some(runtime) = self.engine.runtime.as_mut() {
            let first = runtime.snapshot();
            self.engine.held.first(first);
        }
        self.emit(EngineEvent::SessionChanged { reason: "card" });
        Ok(json!({
            "state": "ready", "phase": "ready", "message": "Card ready", "fraction": 1.0,
            "key": ready.paths.key, "name": name, "card": ready.paths.image.display().to_string(),
            "samples": ready.samples, "audio": has_audio,
            "card_cached": ready.card_cached, "ready_cached": ready.ready_cached,
            "build_seconds": ready.build_seconds, "boot_seconds": ready.boot_seconds,
            "seconds": seconds,
        }))
    }
}
