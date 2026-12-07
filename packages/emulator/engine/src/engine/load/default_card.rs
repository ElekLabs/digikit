//! The card of an image loaded without a `card` parameter: which card bytes the guest starts from.

use super::*;

impl Engine {
    /// The card of an image loaded without a `card` parameter, first match:
    /// 1. the running card of the same device when the user chose it (samples picked in the app): it stays;
    /// 2. a card built from the device's folder (`plus_drive/<device>/` or the user's choice) when the folder holds something the
    ///    device's card takes: built again from the folder as it is now (cached by content), so a new folder applies at a load;
    /// 3. a DT2 image: the running DT2's card. An image of another device never gets the DT2's card (opening a DN2 file in a DT2
    ///    session must not mount it).
    ///
    /// `stock` is the unpatched image when `bytes` is a patched one: the card belongs to the stock firmware.
    pub(in crate::engine) fn default_card(
        &self,
        host: &mut dyn LoadHost,
        bytes: &[u8],
        stock: Option<&[u8]>,
    ) -> Option<PathBuf> {
        host.note_next_auto(None);
        let device = runtime_patch::device_short(bytes)?;
        let running = self
            .loaded
            .as_ref()
            .filter(|l| runtime_patch::device_short(&l.current) == Some(device))
            .and_then(|l| l.card.clone());
        let own = host.auto_card_image();
        if let Some(card) = running.as_ref().filter(|card| Some(*card) != own.as_ref()) {
            return Some(card.clone());
        }
        if let Some(card) = self.card_from_device_folder(
            host,
            device,
            stock.unwrap_or(bytes),
            stock.is_some(),
        ) {
            return Some(card);
        }
        if device != "dt2" {
            return None;
        }
        running
    }

    /// Build (or reuse) the card of `device`'s folder. A folder with nothing for the card, or a build that fails, gives no card (the
    /// load goes on without it); the failure is printed.
    fn card_from_device_folder(
        &self,
        host: &mut dyn LoadHost,
        device: &str,
        syx: &[u8],
        stock: bool,
    ) -> Option<PathBuf> {
        let (dir, files) = host.device_card_folder(device)?;
        // The card belongs to the stock firmware: a patched image that was not patched here names its base in its patch record.
        let found;
        let syx = if stock {
            syx
        } else {
            let mut image = Loaded::stock(syx.to_vec(), None);
            let _ = image.find_base();
            found = image.base.unwrap_or_default();
            &found
        };
        match cards::ensure_card(device, &self.paths.run_dir, syx, &dir, &files, |_, _| {}) {
            Ok((paths, cached, _)) => {
                eprintln!(
                    "card: {} {} from {} ({} files)",
                    if cached { "reusing" } else { "built" },
                    cards::display_path(&paths.image),
                    cards::display_path(&dir),
                    files.len()
                );
                host.note_next_auto(Some((paths.image.clone(), dir)));
                Some(paths.image)
            }
            Err(error) => {
                eprintln!("card: no card from {}: {error}", cards::display_path(&dir));
                None
            }
        }
    }
}
