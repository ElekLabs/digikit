//! The writes of the firmware that replace a sound as a whole, as the hooks tell them: each marks its tracks in [`SoundReplacements`](crate::SoundReplacements).
//! A reload brings the saved values of the same sounds back and is none of them.
use crate::host::Host;

/// Every track a kit can have.
const ALL_TRACKS: u32 = 0xffff;

/// The sound of the Sound object at `sound` was loaded, pasted, cleared or brought back by undo. `tracks` is the count of sound tracks; a Sound of no track of the
/// live kit (a sound of the pool) marks nothing.
pub fn sound_written<H: Host>(host: &H, tracks: u32, sound: u32) {
    let Some(track) = (0..tracks).find(|t| sound != 0 && host.track_sound(*t) == sound) else {
        return;
    };
    mark(host, host.live_kit(), 1 << track);
}

/// Another kit was written to the kit record at `record`: loaded, pasted or cleared.
pub fn kit_written<H: Host>(host: &H, record: u32) {
    mark(host, host.kit_place(record), ALL_TRACKS);
}

/// Undo writes the kit `copy` over the kit `now` at `record`. The undo of an action that did not change the kit (a cleared sequence) writes the same bytes.
pub fn kit_restored<H: Host>(host: &H, record: u32, now: &[u8], copy: &[u8]) {
    // no `!=` of slices: it brings `memcmp` into the file
    if now.len() != copy.len() || now.iter().zip(copy).any(|(a, b)| a != b) {
        kit_written(host, record);
    }
}

fn mark<H: Host>(host: &H, kit: u32, tracks: u32) {
    let stamp = host.project_stamp();
    host.replacements(|r| r.mark(stamp, kit, tracks));
}

#[cfg(test)]
mod tests;
