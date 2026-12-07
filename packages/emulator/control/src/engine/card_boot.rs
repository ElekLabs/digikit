//! Booting a card to its ready state: the guest's part of a card load, run on the plumbing's worker thread.

use std::sync::atomic::AtomicBool;

use digi_coupled::AudioOptions;

use super::*;

/// How far a card's cold boot has come.
pub(crate) struct BootProgress {
    /// 0 to 1.
    pub(crate) fraction: f64,
    pub(crate) icount: u64,
    pub(crate) wall_seconds: f64,
}

/// Boot the firmware `syx` on the card image to the ready state and publish the ready pair into `ready_dir`; the seconds it took.
/// `progress` is told how far the boot has come; `cancel` stops it. A free function: it runs where no engine is.
#[cfg(feature = "sharc")]
pub(crate) fn boot_card_ready(
    syx: &[u8],
    image: &Path,
    ready_dir: &Path,
    audio: &AudioOptions,
    cancel: &AtomicBool,
    mut progress: impl FnMut(BootProgress),
) -> Result<f64, String> {
    let dsp_image = std::fs::canonicalize(&audio.image)
        .map_err(|e| format!("DSP image {}: {e}", audio.image.display()))?;
    let cold_idle = dsp_image
        .parent()
        .map(|parent| parent.join("cold-idle.dsp"))
        .filter(|path| path.is_file())
        .ok_or(
            "cold-idle.dsp not found next to the DSP image (run `mise run emu:ready -- dt2` once)",
        )?;
    let card = elektron_native_boot::card_file::card_from_image(image)?;
    let started = Instant::now();
    digi_coupled::cold::boot_to_ready(
        syx,
        card,
        &digi_coupled::cold::ColdInputs {
            initial_buttons: Vec::new(),
            deliver_exceptions: false,
            image: dsp_image,
            cold_idle,
            cold_state: None,
            dsp_patch: None,
            relax_fs_check: false,
            reset_out: None,
            keep_ram: None,
        },
        ready_dir,
        cancel,
        |p| {
            progress(BootProgress {
                fraction: p.fraction,
                icount: p.icount,
                wall_seconds: p.wall_seconds,
            })
        },
    )?;
    Ok(started.elapsed().as_secs_f64())
}

#[cfg(not(feature = "sharc"))]
pub(crate) fn boot_card_ready(
    _syx: &[u8],
    _image: &Path,
    _ready_dir: &Path,
    _audio: &AudioOptions,
    _cancel: &AtomicBool,
    _progress: impl FnMut(BootProgress),
) -> Result<f64, String> {
    Err("this build has no coupled audio to boot the card with".into())
}
