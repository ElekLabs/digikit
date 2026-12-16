//! The module-store mirror of the loaded device: choosing its folder, resetting it and syncing it on a tick.

use super::*;

/// What the mirror reads: the card as built, the guest's writes over it, and the store's place on the card.
type MirrorView = (
    Box<dyn RandomAccessRead>,
    Vec<emmc_card::CardOverlaySector>,
    plusdrive_format::device_profile::StoreLayout,
);

impl FolderState {
    /// What the mirror reads: the card as built (its image file, or nothing), the guest's writes over it, and the store's place on the
    /// card (the device profile).
    fn mirror_view(engine: &Engine) -> Result<MirrorView, String> {
        let range = engine
            .card_layout()?
            .store
            .ok_or("this device has no module store on its card")?;
        let view = engine.card_view().ok_or("no runtime")?;
        let base: Box<dyn RandomAccessRead> = match view.image {
            Some(image) => Box::new(plusdrive_format::export::FileImage::open(&image)?),
            None => Box::new(plusdrive_format::mirror::EmptyImage),
        };
        Ok((base, view.overlay, range))
    }

    /// The mirror writes to the folder of the loaded device: the user's choice, else `plus_drive/<device>/` (made if missing). A
    /// change of folder starts a new mirror; the caller has flushed the old one to its own folder first.
    pub(super) fn mirror_select(&mut self, engine: &Engine) {
        if engine
            .card_image()
            .is_some_and(|image| cards::private_card(image).is_some())
        {
            self.set_mirror(None);
            return;
        }
        if !self.mirror_on() {
            return;
        }
        let Some(device) = engine.loaded_device() else {
            return;
        };
        if let Some(dir) = self.take_mirror_first() {
            self.folders_mut().set_session(device, dir);
        }
        let Some(dir) = self.folders().folder(device) else {
            self.set_mirror(None);
            return;
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("card: {}: {e}", dir.display());
        }
        if self.mirror().map(|m| &m.dir) != Some(&dir) {
            self.set_mirror(Some(Mirror::new(dir)));
        }
    }

    /// A new runtime: the mirror starts from the store the card holds now (an image's, and what a soft reset carried over), and from the
    /// runtime's own write count.
    pub(super) fn mirror_reset(&mut self, engine: &Engine) {
        if self.mirror().is_none() {
            return;
        }
        let seen = match Self::mirror_view(engine) {
            Ok((base, overlay, range)) => {
                let view = plusdrive_format::OverlayImage::new(base.as_ref(), &overlay);
                plusdrive_format::mirror::store_files(&view, &range)
                    .map(|f| f.into_keys().collect())
                    .unwrap_or_default()
            }
            Err(_) => Default::default(),
        };
        let writes = engine.card_write_count().unwrap_or(0);
        if let Some(m) = self.mirror_mut() {
            m.reset(seen, writes);
        }
    }

    /// Once per pass of the run loop: the card's write count, and the pass itself when the quiet period has run out, or at once while the guest stands still (`carding`: a worker has the floor).
    pub(super) fn mirror_tick(&mut self, engine: &Engine, carding: bool) {
        let Some(writes) = engine.card_write_count() else {
            return;
        };
        let Some(now) = engine.emulated_ms() else {
            return;
        };
        let due = match self.mirror_mut() {
            Some(m) => {
                m.note_writes(writes, now);
                m.due(now, engine.wants_chunk(carding), wall_ms())
            }
            None => false,
        };
        if due {
            let _ = self.mirror_pass(engine);
        }
    }

    /// Mirror the store now. The outcome is kept for `card.folder`.
    pub(super) fn mirror_pass(&mut self, engine: &Engine) -> Result<(), String> {
        let now = engine.emulated_ms().unwrap_or(0);
        let Some(dir) = self.mirror().map(|m| m.dir.clone()) else {
            return Err("no folder is set for the module store".into());
        };
        let outcome = (|| {
            let (base, overlay, range) = Self::mirror_view(engine)?;
            let view = plusdrive_format::OverlayImage::new(base.as_ref(), &overlay);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let out = std::env::var_os("DIGI_PLUSDRIVE_OUT").map_or_else(
                || {
                    self.plusdrive_out_dir()
                        .cloned()
                        .unwrap_or_else(|| PathBuf::from("out/plusdrive"))
                },
                PathBuf::from,
            );
            let backup = out.join("backup").join(format!("mirror-{stamp}"));
            let mut seen = self
                .mirror_mut()
                .map(|m| std::mem::take(&mut m.seen))
                .unwrap_or_default();
            let report =
                plusdrive_format::mirror::mirror_store(&view, &range, &dir, &backup, &mut seen);
            if let Some(m) = self.mirror_mut() {
                m.seen = seen;
            }
            report
        })();
        let result = outcome.as_ref().map(|_| ()).map_err(Clone::clone);
        if let Some(m) = self.mirror_mut() {
            m.done(outcome, now, wall_ms());
        }
        result
    }

    /// At the end of the session: mirror what the quiet period had not reached yet.
    pub(super) fn mirror_flush(&mut self, engine: &Engine) {
        if self.mirror().is_some_and(|m| m.pending() || m.behind())
            && engine.has_runtime()
            && let Err(e) = self.mirror_pass(engine)
        {
            eprintln!("card: the module store was not mirrored: {e}");
        }
    }
}

/// The mirror steps of the controller, on its own folder state and engine.
impl Controller {
    pub(super) fn mirror_select(&mut self) {
        self.folder_state.mirror_select(&self.engine);
    }

    pub(super) fn mirror_reset(&mut self) {
        self.folder_state.mirror_reset(&self.engine);
    }

    pub(super) fn mirror_tick(&mut self) {
        let carding = self.card_job.is_some() || self.engine.patch_booting();
        self.folder_state.mirror_tick(&self.engine, carding);
    }

    pub(super) fn mirror_pass(&mut self) -> Result<(), String> {
        self.folder_state.mirror_pass(&self.engine)
    }

    pub(super) fn mirror_flush(&mut self) {
        self.folder_state.mirror_flush(&self.engine);
    }

    /// The short id of the loaded device (`dt2`, `dn2`).
    pub(super) fn loaded_device(&self) -> Option<&'static str> {
        self.engine.loaded_device()
    }
}

/// The host clock in milliseconds, for the retry of a failed host write.
fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}
