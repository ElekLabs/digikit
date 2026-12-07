//! A card image opened for the runtime: its read-only backing, the first read error it hit and the runtime built on it.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::{Arc, Mutex},
};

use digi_coupled::CoupledRuntime as Runtime;
use emmc_card::{Card, CardIdentity, RandomAccessRead};

use crate::{
    CardReadError, LoadOptions, overlay::apply_saved_overlay, saved_overlay_applied,
};

struct FileBacking {
    file: Mutex<File>,
    len: u64,
    error: Arc<Mutex<Option<String>>>,
}

impl RandomAccessRead for FileBacking {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&self, offset: u64, destination: &mut [u8]) -> usize {
        let mut file = match self.file.lock() {
            Ok(file) => file,
            Err(_) => return 0,
        };
        if let Err(error) = file
            .seek(SeekFrom::Start(offset))
            .and_then(|_| file.read_exact(destination))
        {
            *self.error.lock().expect("backing error mutex") = Some(error.to_string());
            return 0;
        }
        destination.len()
    }
}

type ReadError = CardReadError;

fn card(path: PathBuf) -> Result<(Card, ReadError), String> {
    let metadata = std::fs::metadata(&path).map_err(|e| format!("card image: {e}"))?;
    if !metadata.is_file() || metadata.len() % 512 != 0 {
        return Err("card image must be a regular 512-byte aligned file".into());
    }
    let identity = CardIdentity::from_env()?;
    let blocks = u32::try_from(metadata.len() / 512).map_err(|_| "card image is too large")?;
    if blocks > identity.blocks() {
        return Err(format!(
            "card image has {blocks:#x} sectors, more than the {} identity's {:#x}",
            identity.name(),
            identity.blocks()
        ));
    }
    let error = Arc::new(Mutex::new(None));
    let backing = FileBacking {
        file: Mutex::new(File::open(&path).map_err(|e| format!("card image: {e}"))?),
        len: metadata.len(),
        error: error.clone(),
    };
    let mut card = Card::with_backing(identity, Some(Box::new(backing)))
        .map_err(|e| format!("card: {e:?}"))?;
    apply_saved_overlay(&mut card, &path);
    Ok((card, error))
}

/// Opens the card image at `image` as a fresh card (its saved overlay applied) with the handle of its read errors; `None` is no card.
pub fn card_for(
    image: Option<PathBuf>,
) -> Result<(Option<Card>, Option<ReadError>), String> {
    match image {
        Some(path) => card(path).map(|(card, error)| (Some(card), Some(error))),
        None => Ok((None, None)),
    }
}

/// A runtime of the firmware `bytes` on the card image `image`; `synced` says the card comes from a synced card folder.
pub fn runtime_from(
    bytes: &[u8],
    image: Option<PathBuf>,
    options: &LoadOptions,
    synced: bool,
) -> Result<(Runtime, Option<ReadError>), String> {
    let (card, error) = card_for(image)?;
    let used_card = saved_overlay_applied(card.as_ref(), synced);
    let runtime = options.runtime(bytes, card, used_card)?;
    Ok((runtime, error))
}
