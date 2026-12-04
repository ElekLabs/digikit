//! The webview commands: the session, input, step and load a front end sends.

use super::*;

impl Controller {
    pub(super) fn command(&mut self, command: Command) {
        let command = match command {
            Command::Diagnostics {
                session: token,
                reply,
            } => {
                let result = if token != self.out.session() {
                    Err("stale emulator session".into())
                } else {
                    self.engine
                        .runtime
                        .as_mut()
                        .map(Runtime::diagnostics)
                        .ok_or_else(|| "No firmware selected".into())
                };
                let _ = reply.send(result);
                return;
            }
            Command::AudioStatus {
                session: token,
                reply,
            } => {
                let result = if token != self.out.session() {
                    Err("stale emulator session".into())
                } else {
                    let meter = &mut self.load_meter;
                    self.engine
                        .runtime
                        .as_mut()
                        .map(|runtime| {
                            let mut report = runtime.audio_status().unwrap_or(Value::Null);
                            // The panel's one-second poll also carries the CPU meters.
                            if report.is_object() {
                                report["load"] = poll_load(meter, &runtime.status(), &report);
                            }
                            report
                        })
                        .ok_or_else(|| "No firmware selected".into())
                };
                let _ = reply.send(result);
                return;
            }
            Command::Rpc {
                method,
                params,
                reply,
            } => {
                self.rpc(&method, &params, reply);
                return;
            }
            command => command,
        };
        if !matches!(&command, Command::Load { .. } | Command::Startup { .. }) {
            self.engine.startup_snapshot = None;
        }
        let (request_session, reply) = match &command {
            Command::Diagnostics { .. } | Command::AudioStatus { .. } | Command::Rpc { .. } => {
                unreachable!("handled above")
            }
            Command::Startup { reply } => (self.out.session(), reply.clone()),
            Command::Load { session, reply, .. }
            | Command::Restart { session, reply, .. }
            | Command::Step { session, reply, .. }
            | Command::Button { session, reply, .. }
            | Command::Turn { session, reply, .. }
            | Command::Tap { session, reply, .. }
            | Command::Stop { session, reply } => (*session, reply.clone()),
        };
        if request_session != self.out.session()
            && !matches!(command, Command::Load { .. } | Command::Stop { .. })
        {
            let _ = reply.send(Err("stale emulator session".into()));
            return;
        }
        let result = match command {
            Command::Diagnostics { .. } | Command::AudioStatus { .. } | Command::Rpc { .. } => {
                unreachable!("handled above")
            }
            Command::Startup { .. } => self
                .engine
                .startup_snapshot
                .take()
                .map(Ok)
                .unwrap_or_else(|| self.ui_snapshot("No startup firmware selected")),
            Command::Load {
                session: next,
                bytes,
                card: image,
                ..
            } => self.ui_load(next, bytes, image),
            Command::Restart { next_session, .. } => self.ui_restart(next_session),
            Command::Step { budget, .. } => self.ui_step(budget),
            Command::Button { code, down, .. } => {
                self.engine.ui_input(|runtime| runtime.button(code, down))
            }
            Command::Turn {
                encoder, detents, ..
            } => self
                .engine
                .ui_input(|runtime| runtime.turn(encoder, detents)),
            Command::Tap { code, hold, .. } => self.engine.ui_tap(code, hold),
            Command::Stop { .. } => {
                if request_session < self.out.session() {
                    Err("stale emulator session".into())
                } else {
                    self.out.set_session(request_session);
                    let result = self.ui_snapshot("No firmware selected");
                    if result.is_ok() {
                        self.cancel_card();
                        self.engine.runtime = None;
                        self.engine.loaded = None;
                        self.drop_job();
                    }
                    result
                }
            }
        };
        let _ = reply.send(result);
    }

    fn ui_snapshot(&mut self, missing: &str) -> Result<Snapshot, String> {
        self.engine.ui_snapshot().ok_or_else(|| missing.to_string())
    }

    pub(super) fn ui_load(
        &mut self,
        next: u64,
        bytes: Vec<u8>,
        image: Option<PathBuf>,
    ) -> Result<Snapshot, String> {
        self.engine.startup_snapshot = None;
        if next <= self.out.session() {
            return Err("stale emulator session".into());
        }
        // what the running firmware wrote goes to its own device's folder before the next firmware takes over
        self.mirror_flush();
        self.folder_state.clear_next_auto();
        self.cancel_card();
        self.audio = self.audio_for_base(&cards::sha256_hex(&bytes));
        self.card_last = json!({"state": "idle"});
        self.engine.runtime = None;
        self.read_error = None;
        self.out.set_session(next);
        self.engine.loaded = None;
        self.drop_job();
        if bytes.len() > MAX_SYX {
            return Err("firmware image exceeds 32 MiB cache limit".into());
        }
        let (runtime, error) = runtime_from(
            &bytes,
            image.clone(),
            self.audio.as_ref(),
            self.engine.pacing.playback(),
            self.card_synced(image.as_deref()),
        )?;
        self.adopt_card_folder(image.as_ref());
        self.engine.loaded = Some(Loaded::stock(bytes, image));
        self.install(runtime, error);
        let snapshot = self
            .engine
            .runtime
            .as_mut()
            .expect("new runtime")
            .snapshot();
        self.engine.startup_snapshot = Some(snapshot.clone());
        self.emit(EngineEvent::SessionChanged { reason: "load" });
        Ok(snapshot)
    }

    fn ui_restart(&mut self, next_session: u64) -> Result<Snapshot, String> {
        let Some(loaded) = self.engine.loaded.as_ref() else {
            return Err("No firmware selected".into());
        };
        if next_session <= self.out.session() {
            return Err("stale emulator session".into());
        }
        // The webview restarts from the base firmware (as it always has);
        // an injected DSP change is re-applied by `firmware.load`, not here.
        let (bytes, image) = (
            loaded
                .base
                .clone()
                .unwrap_or_else(|| loaded.current.clone()),
            loaded.card.clone(),
        );
        let image_changed = loaded.current != bytes;
        let synced = self.card_synced(image.as_deref());
        let (runtime, error) = runtime_from(
            &bytes,
            image,
            self.audio.as_ref(),
            self.engine.pacing.playback(),
            synced,
        )?;
        self.out.set_session(next_session);
        self.engine.loaded = self.engine.loaded.take().map(|mut l| {
            if image_changed {
                l.runtime_info = patch_runtime_info(&bytes);
            }
            l.current = bytes;
            l.current_analysis = None;
            l
        });
        self.install(runtime, error);
        self.emit(EngineEvent::SessionChanged { reason: "restart" });
        Ok(self
            .engine
            .runtime
            .as_mut()
            .expect("restarted runtime")
            .snapshot())
    }

    fn ui_step(&mut self, budget: u32) -> Result<Snapshot, String> {
        let (health, out) = (&mut self.health, &self.out);
        let patch_booting = self.patch_job.is_some();
        let step = self.engine.ui_step(budget, patch_booting, &mut |chunk| {
            Self::observe(health, out, chunk)
        })?;
        match step {
            UiStep::Reported(snapshot) => Ok(snapshot),
            UiStep::Stepped(snapshot) => {
                // split: phase 3
                if let Some(error) = self.card_error() {
                    Err(format!("card image read: {error}"))
                } else {
                    Ok(self.engine.give(snapshot))
                }
            }
        }
    }
}
