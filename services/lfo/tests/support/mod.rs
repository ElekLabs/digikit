#![allow(dead_code)] // each test file uses some of it
//! Shared by the test files of the service: a core whose image has the platform table `lfo_waves` (`core/lfo-table`) over `FakeRows`, and the views of the rows the LFO would play.
use dkrt_abi::provider::name_hash;
use dkrt_svc_lfo::shape::SAMPLES;
use dkrt_svc_lfo::waves::{ROW_BYTES, TABLE};
use dkrt_test_support::{FakeCore, Readers, TableDesc, Write};

/// The firmware number of the first added wave (`devices/*.toml`: `lfo_waves` rows from 7).
pub const FIRST: u16 = 7;
/// What a vacated row holds: the table's vacant value stands for "the stock sine".
pub const VACANT: u8 = 0xee;

/// The descriptor of `core/lfo-table`'s table with `waves` rows: one column of 64 bytes, read above the UI task and by the tick's interrupt, so its rows wait for no grace.
pub fn desc(waves: u16) -> TableDesc {
    TableDesc::new(
        name_hash(TABLE),
        waves,
        FIRST,
        Readers::ABOVE_UI | Readers::IRQ,
        0,
        0,
        &[ROW_BYTES as u16],
    )
    .unwrap()
}

/// The image has the table with `waves` rows.
pub fn with_waves(core: &FakeCore, waves: u16) {
    core.set_tables(&[desc(waves)], VACANT);
}

/// A core whose image has the table with `waves` rows.
pub fn core_with_waves(waves: u16) -> FakeCore {
    let core = FakeCore::new();
    with_waves(&core, waves);
    core
}

/// The samples wave `wave` plays now (`None`: the stock sine, the vacant value).
pub fn playing(core: &FakeCore, wave: u32) -> Option<[i16; SAMPLES]> {
    let t = core.tables();
    let d = *t.tables().table(name_hash(TABLE))?.desc();
    let place = u16::try_from(wave.checked_sub(u32::from(FIRST))?).ok()?;
    if place >= d.capacity() || t.writer().is_vacant(&d, place) {
        return None;
    }
    let row = t.writer().row(&d, place);
    Some(core::array::from_fn(|i| {
        i16::from_be_bytes([row[2 * i], row[2 * i + 1]])
    }))
}

/// The writes the table made so far, in order.
pub fn writes(core: &FakeCore) -> Vec<Write> {
    core.tables().writer().log().to_vec()
}

/// The words the loader resolves for the file (`DKRT_LFO_FW`: the stock parameter table, then the rows of the three WAVE parameters), which the service reads when it starts. Zero: no firmware.
pub fn set_firmware(table: u32, rows: [u32; 3]) {
    for (w, v) in dkrt_svc_lfo::lfo::HOST_FW
        .iter()
        .zip([table, rows[0], rows[1], rows[2]])
    {
        w.store(v, core::sync::atomic::Ordering::Relaxed);
    }
}
