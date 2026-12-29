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
                    self.engine.diagnostics().map_err(|e| e.message)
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
                    let gate = self.engine.idle_status();
                    let asleep = gate.asleep;
                    let unavailable = gate.unsupported.filter(|_| gate.enabled);
                    let meter = &mut self.load_meter;
                    self.engine
                        .with_runtime(|runtime| {
                            let mut report = runtime.audio_status().unwrap_or(Value::Null);
                            // The panel's one-second poll also carries the CPU meters and whether the idle gate stands the guest still.
                            if report.is_object() {
                                report["load"] = poll_load(meter, &runtime.status(), &report);
                                report["idle"] = asleep.into();
                                report["idle_unavailable"] = unavailable.into();
                            }
                            Ok(report)
                        })
                        .map_err(|e| e.message)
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
        if !matches!(&command, Command::Step { .. } | Command::Stop { .. }) {
            self.engine.wake_idle();
        }
        if !matches!(&command, Command::Load { .. } | Command::Startup { .. }) {
            self.engine.set_startup_snapshot(None);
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
                .take_startup_snapshot()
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
                        self.engine.unload();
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
        self.engine.set_startup_snapshot(None);
        if next <= self.out.session() {
            return Err("stale emulator session".into());
        }
        // what the running firmware wrote goes to its own device's folder before the next firmware takes over
        self.mirror_flush();
        self.folder_state.clear_next_auto();
        self.cancel_card();
        let audio = self.engine.audio_for_base(&cards::sha256_hex(&bytes));
        self.engine.forget_firmware(audio);
        self.card_last = json!({"state": "idle"});
        self.out.set_session(next);
        self.drop_job();
        if bytes.len() > MAX_SYX {
            return Err("firmware image exceeds 32 MiB cache limit".into());
        }
        let (runtime, error) = runtime_from(
            &bytes,
            image.clone(),
            &self.engine.load_options(),
            self.card_synced(image.as_deref()),
        )?;
        self.adopt_card_folder(image.as_ref());
        let snapshot = self
            .engine
            .install_stock_from_ui(bytes, image, runtime, error);
        self.settle_install();
        self.emit(EngineEvent::SessionChanged { reason: "load" });
        Ok(snapshot)
    }

    fn ui_restart(&mut self, next_session: u64) -> Result<Snapshot, String> {
        let Some(loaded) = self.engine.loaded() else {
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
                .unwrap_or_else(|| loaded.current.to_vec()),
            loaded.card.clone(),
        );
        let synced = self.card_synced(image.as_deref());
        let (runtime, error) = runtime_from(&bytes, image, &self.engine.load_options(), synced)?;
        self.out.set_session(next_session);
        let snapshot = self.engine.install_restart_from_ui(bytes, runtime, error);
        self.settle_install();
        self.emit(EngineEvent::SessionChanged { reason: "restart" });
        Ok(snapshot)
    }

    fn ui_step(&mut self, budget: u32) -> Result<Snapshot, String> {
        let (health, out) = (&mut self.health, &self.out);
        let patch_booting = self.engine.patch_booting();
        let step = self.engine.ui_step(budget, patch_booting, &mut |chunk| {
            Self::observe(health, out, chunk)
        })?;
        match step {
            UiStep::Reported(snapshot) => Ok(snapshot),
            UiStep::Stepped(snapshot) => {
                if let Some(error) = self.engine.card_error() {
                    Err(format!("card image read: {error}"))
                } else {
                    Ok(self.engine.give(snapshot))
                }
            }
        }
    }
}
