//! The webview commands: the session, input, step and load a front end sends.

use super::*;

impl Controller {
    pub(super) fn command(&mut self, command: Command) {
        let command = match command {
            Command::Diagnostics {
                session: token,
                reply,
            } => {
                let result = if token != self.session {
                    Err("stale emulator session".into())
                } else {
                    self.runtime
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
                let result = if token != self.session {
                    Err("stale emulator session".into())
                } else {
                    let meter = &mut self.load_meter;
                    self.runtime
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
            self.startup_snapshot = None;
        }
        let (request_session, reply) = match &command {
            Command::Diagnostics { .. } | Command::AudioStatus { .. } | Command::Rpc { .. } => {
                unreachable!("handled above")
            }
            Command::Startup { reply } => (self.session, reply.clone()),
            Command::Load { session, reply, .. }
            | Command::Restart { session, reply, .. }
            | Command::Step { session, reply, .. }
            | Command::Button { session, reply, .. }
            | Command::Turn { session, reply, .. }
            | Command::Tap { session, reply, .. }
            | Command::Stop { session, reply } => (*session, reply.clone()),
        };
        if request_session != self.session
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
                self.ui_input(|runtime| runtime.button(code, down))
            }
            Command::Turn {
                encoder, detents, ..
            } => self.ui_input(|runtime| runtime.turn(encoder, detents)),
            Command::Tap { code, hold, .. } => self.ui_tap(code, hold),
            Command::Stop { .. } => {
                if request_session < self.session {
                    Err("stale emulator session".into())
                } else {
                    self.session = request_session;
                    let result = self.ui_snapshot("No firmware selected");
                    if result.is_ok() {
                        self.cancel_card();
                        self.runtime = None;
                        self.loaded = None;
                        self.job = None;
                    }
                    result
                }
            }
        };
        let _ = reply.send(result);
    }

    fn ui_snapshot(&mut self, missing: &str) -> Result<Snapshot, String> {
        let snapshot = self
            .runtime
            .as_mut()
            .ok_or_else(|| missing.to_string())
            .map(Runtime::snapshot)?;
        Ok(self.held.give(snapshot))
    }

    pub(super) fn ui_load(
        &mut self,
        next: u64,
        bytes: Vec<u8>,
        image: Option<PathBuf>,
    ) -> Result<Snapshot, String> {
        self.startup_snapshot = None;
        if next <= self.session {
            return Err("stale emulator session".into());
        }
        // what the running firmware wrote goes to its own device's folder before the next firmware takes over
        self.mirror_flush();
        self.folder_state.clear_next_auto();
        self.cancel_card();
        self.audio = self.audio_for_base(&cards::sha256_hex(&bytes));
        self.card_last = json!({"state": "idle"});
        self.runtime = None;
        self.read_error = None;
        self.session = next;
        self.loaded = None;
        self.job = None;
        if bytes.len() > MAX_SYX {
            return Err("firmware image exceeds 32 MiB cache limit".into());
        }
        let (runtime, error) = runtime_from(
            &bytes,
            image.clone(),
            self.audio.as_ref(),
            self.pacing.playback(),
            self.card_synced(image.as_deref()),
        )?;
        self.adopt_card_folder(image.as_ref());
        self.loaded = Some(Loaded::stock(bytes, image));
        self.install(runtime, error);
        let snapshot = self.runtime.as_mut().expect("new runtime").snapshot();
        self.startup_snapshot = Some(snapshot.clone());
        self.emit("session.changed", json!({"reason": "load"}));
        Ok(snapshot)
    }

    fn ui_restart(&mut self, next_session: u64) -> Result<Snapshot, String> {
        let Some(loaded) = self.loaded.as_ref() else {
            return Err("No firmware selected".into());
        };
        if next_session <= self.session {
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
            self.pacing.playback(),
            synced,
        )?;
        self.session = next_session;
        self.loaded = self.loaded.take().map(|mut l| {
            if image_changed {
                l.runtime_info = patch_runtime_info(&bytes);
            }
            l.current = bytes;
            l.current_analysis = None;
            l
        });
        self.install(runtime, error);
        self.emit("session.changed", json!({"reason": "restart"}));
        Ok(self.runtime.as_mut().expect("restarted runtime").snapshot())
    }

    fn ui_input(
        &mut self,
        action: impl FnOnce(&mut Runtime) -> Result<(), String>,
    ) -> Result<Snapshot, String> {
        let runtime = self
            .runtime
            .as_mut()
            .ok_or_else(|| "No firmware selected".to_string())?;
        action(runtime)?;
        let snapshot = runtime.snapshot();
        Ok(self.held.give(snapshot))
    }

    fn ui_tap(&mut self, code: u8, hold: u32) -> Result<Snapshot, String> {
        let runtime = self
            .runtime
            .as_mut()
            .ok_or_else(|| "No firmware selected".to_string())?;
        runtime.button(code, true)?;
        let held = (hold.clamp(1, 100_000_000)) as u64;
        let initial = runtime.snapshot();
        let start = initial.status.icount;
        let mut status = initial.status;
        let mut frame = initial.frame;
        let mut leds = initial.leds;
        let mut rgb = initial.rgb;
        let result = loop {
            let remaining = held.saturating_sub(status.icount.saturating_sub(start));
            if remaining == 0 {
                break Ok(Snapshot {
                    status,
                    frame,
                    leds,
                    rgb,
                    polled: false,
                });
            }
            let snapshot = runtime.step_chunk(remaining.min(u64::from(STEP_CHUNK)) as u32);
            if let Some(error) = snapshot.status.error.clone() {
                break Err(error);
            }
            status = snapshot.status;
            if snapshot.frame.is_some() {
                frame = snapshot.frame;
            }
            if snapshot.leds.is_some() {
                leds = snapshot.leds;
                rgb = snapshot.rgb;
            }
        };
        let released = runtime.button(code, false);
        match (result, released) {
            (Ok(snapshot), Ok(())) => Ok(self.held.give(snapshot)),
            (Err(error), _) | (_, Err(error)) => Err(error),
        }
    }

    fn ui_step(&mut self, budget: u32) -> Result<Snapshot, String> {
        if self.runtime.is_none() {
            return Err("No firmware selected".into());
        }
        // Something else advances the guest: report, do not step.
        if self.mode == Mode::Free && self.job.is_none() {
            // Do not wait for the DSP frames in flight while free running.
            let snapshot = self.runtime.as_mut().expect("runtime").peek();
            let mut snapshot = self.held.give(snapshot);
            snapshot.polled = true;
            return Ok(snapshot);
        }
        if self.mode != Mode::Ui || self.job.is_some() {
            return self
                .ui_snapshot("No firmware selected")
                .map(|mut snapshot| {
                    snapshot.polled = true;
                    snapshot
                });
        }
        let mut budget = budget;
        if self.scenario_run.is_some() {
            budget = self.scenario_tick(budget)?;
        }
        let runtime = self.runtime.as_mut().expect("runtime");
        let snapshot = runtime.step_chunk(budget.min(STEP_CHUNK));
        self.watch(&snapshot.status);
        if let Some(error) = self.card_error() {
            Err(format!("card image read: {error}"))
        } else {
            Ok(self.held.give(snapshot))
        }
    }
}
