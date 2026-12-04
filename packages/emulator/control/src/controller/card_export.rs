//! Exporting the card: its layout, the export itself and the one a finished card job runs.

use super::*;

impl Controller {
    /// `mem.cf.poke {addr, value}`: write one longword of SDRAM (a test aid: break the guest on
    /// purpose to exercise `fault`/`stall`). Not part of the replay record.
    /// `card.export {dir?, out?, prune?, working_project?}`: bring a +Drive folder up to date with what the firmware wrote to the
    /// card (finding 24). `dir` defaults to the folder the card was loaded from.
    /// The whole tree goes to `<out>/export/<stamp>/` first (`out` defaults to `$DIGI_PLUSDRIVE_OUT` or
    /// `out/plusdrive`), then only new or changed files are copied, each replaced file moved to
    /// `<out>/backup/<stamp>/`. Files the firmware deleted are listed; `prune` moves them to the backup. The working
    /// project (`.mmcfs/boot/050000.bin`, rewritten by the firmware at every start) is left out unless `working_project`.
    pub(super) fn rpc_card_export(&mut self, p: &Params) -> RpcResult {
        let explicit = p.opt_str("dir")?.map(PathBuf::from);
        let out = p.opt_str("out")?.map(PathBuf::from);
        let prune = p.opt_bool("prune")?.unwrap_or(false);
        let working = p.opt_bool("working_project")?.unwrap_or(false);
        let report = self
            .export_card(explicit, out, prune, working)
            .map_err(RpcError::io)?;
        Ok(json!({
            "added": report.added, "replaced": report.replaced, "unchanged": report.unchanged.len(),
            "deleted_by_firmware": report.deleted_by_firmware, "pruned": report.pruned, "kept": report.kept,
            "issues": report.issues,
            "export_dir": report.export_dir.display().to_string(),
            "backup_dir": report.backup_dir.display().to_string(),
        }))
    }

    fn export_card(
        &mut self,
        explicit: Option<PathBuf>,
        out: Option<PathBuf>,
        prune: bool,
        working_project: bool,
    ) -> Result<plusdrive_format::export::Report, String> {
        let image = self
            .engine
            .loaded
            .as_ref()
            .and_then(|l| l.card.clone())
            .ok_or("no card is loaded")?;
        let folder = match (&explicit, &self.card_folder) {
            (Some(dir), _) => dir.clone(),
            (None, Some(f)) if f.image == image => f.dir.clone(),
            _ => return Err("no +Drive folder is known for this card; pass dir".into()),
        };
        let overlay = self
            .engine
            .runtime
            .as_ref()
            .map(|r| r.card_overlay())
            .ok_or("no runtime")?;
        let base = plusdrive_format::export::FileImage::open(&image)?;
        let mut options = plusdrive_format::export::Options::new(out.unwrap_or_else(|| {
            std::env::var_os("DIGI_PLUSDRIVE_OUT").map_or_else(
                || {
                    self.plusdrive_out_dir
                        .clone()
                        .unwrap_or_else(|| PathBuf::from("out/plusdrive"))
                },
                PathBuf::from,
            )
        }));
        options.prune = prune;
        options.include_working_project = working_project;
        let layout = self.card_layout()?;
        plusdrive_format::export::export(&base, &overlay, &folder, &layout, &options)
    }

    /// The card layout of the running device (its profile's `[card]` section), found by the base firmware's hash.
    pub(super) fn card_layout(&self) -> Result<plusdrive_format::CardLayout, String> {
        let loaded = self.engine.loaded.as_ref().ok_or("no firmware is loaded")?;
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

    /// At quit: save the firmware's card writes next to the image (`overlay.bin`, merged over an older one, so a
    /// session that did not start from it loses nothing), then, for a synced card, export them to its folder.
    /// Failures are printed: the quit goes on.
    ///
    /// Nothing is saved, mirrored or exported unless the firmware reached ready in this session (a ready snapshot
    /// restored at load counts: its counters come with it): a boot that was cut short holds half-finished card
    /// writes, and saved over the old overlay they would keep the next boot from reaching ready. The same holds
    /// after `card.reset_overlay`, whose runtime still holds the sectors that were set aside.
    pub(super) fn finish_card(&mut self) {
        let Some(runtime) = self.engine.runtime.as_mut() else {
            return;
        };
        let ready = runtime.status().ready;
        if !ready || self.overlay_set_aside {
            if self.card_folder.is_some() || self.folder_state.mirror().is_some() {
                eprintln!(
                    "card: the card changes of this session were not saved because {}",
                    if self.overlay_set_aside {
                        "the saved overlay was set aside (card.reset_overlay)"
                    } else {
                        "the firmware never reached ready"
                    }
                );
            }
            return;
        }
        self.mirror_flush();
        let Some(folder) = self.card_folder.as_ref().filter(|f| f.sync) else {
            return;
        };
        let (image, dir, out) = (folder.image.clone(), folder.dir.clone(), folder.out.clone());
        if self.engine.loaded.as_ref().and_then(|l| l.card.as_ref()) != Some(&image) {
            return;
        }
        let Some(overlay) = self.engine.runtime.as_ref().map(|r| r.card_overlay()) else {
            return;
        };
        let path = overlay_path(&image);
        if !overlay.is_empty() {
            let merged = merge_overlay(std::fs::read(&path).ok(), overlay);
            let partial = path.with_extension("bin.part");
            let saved = std::fs::write(&partial, plusdrive_format::encode_overlay(&merged))
                .and_then(|()| std::fs::rename(&partial, &path));
            if let Err(error) = saved {
                eprintln!("card: could not save {}: {error}", path.display());
            }
        }
        let dir_shown = dir.clone();
        match self.export_card(Some(dir), out, false, false) {
            Ok(report) => eprintln!(
                "card: exported {} changed files to {} ({} added, {} replaced; {} deleted by the firmware, kept; {} issues); backup {}",
                report.added.len() + report.replaced.len(),
                display_path(&dir_shown),
                report.added.len(),
                report.replaced.len(),
                report.deleted_by_firmware.len(),
                report.issues.len(),
                report.backup_dir.display()
            ),
            Err(error) => eprintln!("card: export failed: {error}"),
        }
    }
}
