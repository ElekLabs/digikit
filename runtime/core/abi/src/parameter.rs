//! The shapes of the parameter store (docs/design/parameter-access.md): what a caller is told of a parameter (`ParameterInfo`), how a service that owns parameters is asked
//! for one (`ParameterPlace`) and what it answers (`ParameterRange`, `RowCode`), the track of a call (`Track`) and the tracks a caller may name on each device
//! (`TrackLimits`). A parameter is named by its `TargetId` (`binding`): its module and its id there.
use crate::platform::DeviceProfile;
use crate::profiles;

/// The module part of the id of a knob of the device itself: no module's, whose ids hold a `/`. The service that owns those knobs answers for it.
pub const DEVICE_KNOBS: u32 = dkheader::name_hash("device");

/// The scope of a device knob, by the kind in the top 4 bits of its item number; `None` for a kind that does not exist. Kind 0 is a knob of a sound track. An
/// effect's knob or a parameter without a track takes another kind.
pub const fn device_scope(item: u32) -> Option<u8> {
    match item >> 28 {
        0 => Some(SCOPE_TRACK),
        _ => None,
    }
}

/// The bytes of a label, with its NUL padding: the longest label of the parameter declarations (docs/design/parameter-table.md).
pub const LABEL_BYTES: usize = 32;
/// The bytes of a short label, as `LABEL_BYTES`.
pub const SHORT_LABEL_BYTES: usize = 16;

/// `ParameterInfo::scope`: one value for each track.
pub const SCOPE_TRACK: u8 = 1;
/// `ParameterInfo::scope`: one value for the kit (an effect's knob), stored on the device's FX track.
pub const SCOPE_KIT: u8 = 2;
/// `ParameterInfo::scope`: one value of a module, on no track: a setting that the module keeps in a word of its own.
pub const SCOPE_MODULE: u8 = 3;
/// `ParameterInfo::flags`: an LFO may not move it.
pub const PARAMETER_NO_LFO: u8 = 2;
/// `ParameterInfo::flags`: a choice (a list or a picker), not a number.
pub const PARAMETER_CHOICE: u8 = 4;

/// The values the firmware's row of a parameter holds: raw, the knob value times 256.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(C)]
pub struct ParameterRange {
    pub min: i32,
    pub max: i32,
    pub def: i32,
}

/// What a caller is told of one parameter (`dk_param_info` of `<dk/platform/parameters.h>`). Plain data in C layout: labels are copied, never pointed to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct ParameterInfo {
    pub label: [u8; LABEL_BYTES],
    pub short_label: [u8; SHORT_LABEL_BYTES],
    /// `min`, `max` and `def` of the C struct.
    pub range: ParameterRange,
    /// `SCOPE_TRACK`, `SCOPE_KIT` or `SCOPE_MODULE`.
    pub scope: u8,
    pub flags: u8,
    pub reserved: [u8; 2],
}

const _: () = assert!(core::mem::size_of::<ParameterInfo>() == 64);

impl ParameterInfo {
    /// A buffer to fill.
    pub const EMPTY: ParameterInfo = ParameterInfo {
        label: [0; LABEL_BYTES],
        short_label: [0; SHORT_LABEL_BYTES],
        range: ParameterRange {
            min: 0,
            max: 0,
            def: 0,
        },
        scope: 0,
        flags: 0,
        reserved: [0; 2],
    };
}

/// A track number, from 0, as a caller names it or as the firmware takes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Track(pub u32);

/// Where a declared parameter stands in its module's tables: all a service needs to find its own row of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct ParameterPlace {
    /// The module: record index + 1.
    pub owner: u8,
    /// A `declared::unit_kind`.
    pub unit_kind: u8,
    /// The place of its machine or effect in that table of the module.
    pub unit: u16,
    /// Its place among the parameters of that unit, in table order.
    pub in_unit: u16,
    /// Its place among the module's parameters of `unit_kind`, counted unit by unit in table order.
    pub in_kind: u16,
}

/// The firmware's number of a parameter: the `code` of its setter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct RowCode(pub u32);

/// The tracks of one device that a caller may name for a parameter. The firmware's own functions check no track, so this is the only bound: a track that is not here (the
/// analog tracks of a device that has them) never reaches the firmware. The facts are the device profile's (`DeviceProfile::sound_tracks`, `fx_track`), taken here at
/// compile time, so that they come with the file that reads them and are right on any image. With them the one other fact of a device's tracks that such a file needs: how
/// many machine types the firmware itself has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TrackLimits {
    /// `[digikit] id`.
    pub device: u32,
    /// The tracks `0 .. sound_tracks` hold a sound of their own that may be read and written.
    pub sound_tracks: u32,
    /// The track that holds the effects; `None`: no effect value of the device may be read or written.
    pub fx_track: Option<u32>,
    /// The stock machine types are `0 .. stock_machine_types` (`DeviceProfile::stock_machine_types`).
    pub stock_machine_types: u32,
}

impl TrackLimits {
    /// The limits of the device `id`; `None`, which refuses every track, for a device the files do not list.
    pub fn of(device: u32) -> Option<&'static TrackLimits> {
        // a loop, not an iterator: the search over a few rows costs the image a tenth of it
        let mut i = 0;
        while i < TRACK_LIMITS.len() {
            if TRACK_LIMITS[i].device == device {
                return Some(&TRACK_LIMITS[i]);
            }
            i += 1;
        }
        None
    }

    /// Whether `track` may be written at all: a track with a sound, or the FX track.
    #[inline(always)]
    pub fn writable(&self, track: u32) -> bool {
        track < self.sound_tracks || self.fx_track == Some(track)
    }
}

static TRACK_LIMITS: [TrackLimits; profiles::ALL.len()] = {
    let mut all = [TrackLimits {
        device: 0,
        sound_tracks: 0,
        fx_track: None,
        stock_machine_types: 0,
    }; profiles::ALL.len()];
    let mut i = 0;
    while i < all.len() {
        let p = &profiles::ALL[i];
        all[i] = TrackLimits {
            device: p.id,
            sound_tracks: p.sound_tracks,
            fx_track: p.fx_track,
            stock_machine_types: p.stock_machine_types,
        };
        i += 1;
    }
    all
};

/// The logical keys under which a parameter is not turned: the stock parameter page tests them before its knob writes (docs/design/parameter-access.md, rule 3).
pub const MODE_KEYS: [u32; 3] = [
    dkrt_sdk::keys::TRK,
    dkrt_sdk::keys::FUNC,
    dkrt_sdk::keys::PAGE,
];

/// The firmware's ids of the mode keys on one device.
type ModeKeyCodes = (u32, [u32; MODE_KEYS.len()]);

const fn codes_of(p: &DeviceProfile) -> ModeKeyCodes {
    let mut codes = [0; MODE_KEYS.len()];
    let mut i = 0;
    while i < MODE_KEYS.len() {
        codes[i] = p.key_codes[MODE_KEYS[i] as usize] as u32;
        i += 1;
    }
    (p.id, codes)
}

/// Worked out at compile time, so that asking costs no table of whole profiles.
const MODE_KEY_CODES: [ModeKeyCodes; profiles::ALL.len()] = {
    let mut all = [(0, [0; MODE_KEYS.len()]); profiles::ALL.len()];
    let mut i = 0;
    while i < all.len() {
        all[i] = codes_of(&profiles::ALL[i]);
        i += 1;
    }
    all
};

/// Is a mode key held on the device `device`? `down` asks the firmware for one key id. A key the device lacks is never held.
pub fn mode_key_held(device: u32, down: impl Fn(u32) -> bool) -> bool {
    MODE_KEY_CODES
        .iter()
        .find(|(id, _)| *id == device)
        .is_some_and(|(_, codes)| codes.iter().any(|&code| code != 0 && down(code)))
}
