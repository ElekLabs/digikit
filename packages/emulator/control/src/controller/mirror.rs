//! The module-store mirror of the loaded device: choosing its folder, resetting it and syncing it on a tick.

use super::*;

impl Controller {
    /// What the mirror reads: the card as built (its image file, or nothing), the guest's writes over it, and the store's place on the
    /// card (the device profile).
    fn mirror_view(
        &mut self,
    ) -> Result<
        (
            Box<dyn RandomAccessRead>,
            Vec<emmc_card::CardOverlaySector>,
            plusdrive_format::device_profile::StoreLayout,
        ),
        String,
    > {
        let range = self
            .card_layout()?
            .store
            .ok_or("this device has no module store on its card")?;
        let base: Box<dyn RandomAccessRead> =
            match self.engine.loaded.as_ref().and_then(|l| l.card.clone()) {
                Some(image) => Box::new(plusdrive_format::export::FileImage::open(&image)?),
                None => Box::new(plusdrive_format::mirror::EmptyImage),
            };
        let overlay = self
            .engine
            .runtime
            .as_ref()
            .map(|r| r.card_overlay())
            .ok_or("no runtime")?;
        Ok((base, overlay, range))
    }

    /// The short id of the loaded device (`dt2`, `dn2`).
    pub(super) fn loaded_device(&self) -> Option<&'static str> {
        let loaded = self.engine.loaded.as_ref()?;
        runtime_patch::device_short(&loaded.current)
            .or_else(|| loaded.base.as_deref().and_then(runtime_patch::device_short))
    }

    /// The mirror writes to the folder of the loaded device: the user's choice, else `plus_drive/<device>/` (made if missing). A
    /// change of folder starts a new mirror; the caller has flushed the old one to its own folder first.
    pub(super) fn mirror_select(&mut self) {
        if self
            .engine
            .loaded
            .as_ref()
            .and_then(|l| l.card.as_deref())
            .is_some_and(|image| cards::private_card(image).is_some())
        {
            self.folder_state.set_mirror(None);
            return;
        }
        if !self.folder_state.mirror_on() {
            return;
        }
        let Some(device) = self.loaded_device() else {
            return;
        };
        if let Some(dir) = self.folder_state.take_mirror_first() {
            self.folder_state.folders_mut().set_session(device, dir);
        }
        let Some(dir) = self.folder_state.folders().folder(device) else {
            self.folder_state.set_mirror(None);
            return;
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("card: {}: {e}", dir.display());
        }
        if self.folder_state.mirror().map(|m| &m.dir) != Some(&dir) {
            self.folder_state.set_mirror(Some(Mirror::new(dir)));
        }
    }

    /// A new runtime: the mirror starts from the store the card holds now (an image's, and what a soft reset carried over), and from the
    /// runtime's own write count.
    pub(super) fn mirror_reset(&mut self) {
        if self.folder_state.mirror().is_none() {
            return;
        }
        let seen = match self.mirror_view() {
            Ok((base, overlay, range)) => {
                let view = plusdrive_format::OverlayImage::new(base.as_ref(), &overlay);
                plusdrive_format::mirror::store_files(&view, &range)
                    .map(|f| f.into_keys().collect())
                    .unwrap_or_default()
            }
            Err(_) => Default::default(),
        };
        let writes = self
            .engine
            .runtime
            .as_ref()
            .map_or(0, |r| r.card_write_count());
        if let Some(m) = self.folder_state.mirror_mut() {
            m.reset(seen, writes);
        }
    }

    /// Once per pass of the run loop: the card's write count, and the pass itself when the quiet period has run out.
    pub(super) fn mirror_tick(&mut self) {
        let Some(writes) = self.engine.runtime.as_ref().map(|r| r.card_write_count()) else {
            return;
        };
        let now = Instant::now();
        let due = match self.folder_state.mirror_mut() {
            Some(m) => {
                m.note_writes(writes, now);
                m.due(now)
            }
            None => false,
        };
        if due {
            let _ = self.mirror_pass();
        }
    }

    /// Mirror the store now. The outcome is kept for `card.folder`.
    pub(super) fn mirror_pass(&mut self) -> Result<(), String> {
        let now = Instant::now();
        let Some(dir) = self.folder_state.mirror().map(|m| m.dir.clone()) else {
            return Err("no folder is set for the module store".into());
        };
        let outcome = (|| {
            let (base, overlay, range) = self.mirror_view()?;
            let view = plusdrive_format::OverlayImage::new(base.as_ref(), &overlay);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let out = std::env::var_os("DIGI_PLUSDRIVE_OUT").map_or_else(
                || {
                    self.plusdrive_out_dir
                        .clone()
                        .unwrap_or_else(|| PathBuf::from("out/plusdrive"))
                },
                PathBuf::from,
            );
            let backup = out.join("backup").join(format!("mirror-{stamp}"));
            let mut seen = self
                .folder_state
                .mirror_mut()
                .map(|m| std::mem::take(&mut m.seen))
                .unwrap_or_default();
            let report =
                plusdrive_format::mirror::mirror_store(&view, &range, &dir, &backup, &mut seen);
            if let Some(m) = self.folder_state.mirror_mut() {
                m.seen = seen;
            }
            report
        })();
        let result = outcome.as_ref().map(|_| ()).map_err(Clone::clone);
        if let Some(m) = self.folder_state.mirror_mut() {
            m.done(outcome, now);
        }
        result
    }

    /// At the end of the session: mirror what the quiet period had not reached yet.
    pub(super) fn mirror_flush(&mut self) {
        if self
            .folder_state
            .mirror()
            .is_some_and(|m| m.pending() || m.behind())
            && self.engine.runtime.is_some()
        {
            if let Err(e) = self.mirror_pass() {
                eprintln!("card: the module store was not mirrored: {e}");
            }
        }
    }
}
