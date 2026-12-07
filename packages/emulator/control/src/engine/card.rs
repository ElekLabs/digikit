//! The card the runtime is on: what it holds beyond the image, the first read error its backing hit, and installing a card the
//! plumbing built.
//!
//! The plumbing builds a card (the +Drive folder into an image) and hands the engine its path; the engine never reads a folder. What
//! the plumbing writes to its files (the mirror, the export, the saved overlay) it reads from [`Engine::card_view`] and
//! [`Engine::card_write_count`].

use super::*;

/// What a card mount needs besides the image.
pub(crate) struct CardMount {
    /// The card image the plumbing built.
    pub(crate) image: PathBuf,
    /// The ready snapshot and DSP state of the card, when the load has coupled audio.
    pub(crate) ready: Option<(PathBuf, PathBuf)>,
}

/// The card as the guest sees it: the image the plumbing built and the writes the guest laid over it.
pub(crate) struct CardView {
    /// The card image, or `None` for a runtime without one.
    pub(crate) image: Option<PathBuf>,
    pub(crate) overlay: Vec<emmc_card::CardOverlaySector>,
}

impl Engine {
    /// The first error the card image's backing hit since the last call; a runtime stops on it.
    pub(crate) fn card_error(&mut self) -> Option<String> {
        self.read_error
            .as_ref()
            .and_then(|error| error.lock().ok().and_then(|mut slot| slot.take()))
    }

    /// The saved overlay of the card was set aside (`card.reset_overlay`): the runtime still holds its sectors, so nothing of this
    /// session's card writes may be saved. A new runtime clears it.
    pub(crate) fn overlay_set_aside(&self) -> bool {
        self.overlay_set_aside
    }

    pub(crate) fn set_overlay_aside(&mut self) {
        self.overlay_set_aside = true;
    }

    /// The card image and the guest's writes over it, or `None` without a runtime.
    pub(crate) fn card_view(&self) -> Option<CardView> {
        let overlay = self.runtime.as_ref()?.card_overlay();
        Some(CardView {
            image: self.card_image().map(Path::to_path_buf),
            overlay,
        })
    }

    /// The guest's card writes and their count, for saving the card. `require_ready` refuses a firmware still booting.
    pub(crate) fn card_overlay(
        &mut self,
        require_ready: bool,
    ) -> EngineResult<(Vec<emmc_card::CardOverlaySector>, u64)> {
        self.with_runtime(|r| {
            if require_ready && !r.status().ready {
                return Err(EngineError::new(
                    ErrorKind::Busy,
                    "wait for the emulator to finish booting before saving its card",
                ));
            }
            Ok((r.card_overlay(), r.card_write_count()))
        })
    }

    /// How many card writes the guest has made, or `None` without a runtime.
    pub(crate) fn card_write_count(&self) -> Option<u64> {
        self.runtime.as_ref().map(|r| r.card_write_count())
    }

    /// The card layout of the running device (its profile's `[card]` section), found by the base firmware's hash.
    pub(crate) fn card_layout(&self) -> Result<plusdrive_format::CardLayout, String> {
        let loaded = self.loaded.as_ref().ok_or("no firmware is loaded")?;
        let registry =
            plusdrive_format::device_profile::Registry::load().map_err(|e| e.to_string())?;
        let (device, _) = registry
            .identify(&loaded.base_sha)
            .map_err(|e| e.to_string())?;
        device
            .card
            .clone()
            .ok_or_else(|| format!("device {} has no [card] layout", device.short))
    }

    /// Install a runtime of `syx` on the card the plumbing built, restoring its ready state when it has one; whether the runtime has
    /// audio. The card's firmware is the loaded one: `sync` says it comes from a synced card folder.
    pub(crate) fn install_card(
        &mut self,
        syx: &[u8],
        mount: CardMount,
        sync: bool,
    ) -> Result<bool, String> {
        let mut options = self.load_options();
        if let Some((snapshot, dsp)) = mount.ready {
            options = options.with_ready_state(snapshot, dsp);
        }
        let (card, error) = (self.open_card)(Some(mount.image.clone()))?;
        let used_card = saved_overlay_applied(card.as_ref(), sync);
        let runtime = options.runtime(syx, card, used_card)?;
        let has_audio = runtime.has_audio();
        if let Some(loaded) = self.loaded.as_mut() {
            loaded.card = Some(mount.image);
        }
        self.set_audio(options.audio().cloned());
        self.install(runtime, error);
        // The webview's pump never sees the restore; hand it the first frame.
        if let Some(runtime) = self.runtime.as_mut() {
            let first = runtime.snapshot();
            self.held.first(first);
        }
        self.emit(EngineEvent::SessionChanged { reason: "card" });
        Ok(has_audio)
    }
}
