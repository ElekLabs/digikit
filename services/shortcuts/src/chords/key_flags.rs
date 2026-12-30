//! `KeyFlags`: the flags of a firmware key event, read with the device's bits (`[input.key_flags]`).
use dkrt_abi::platform::DeviceProfile;

/// The `flags` of a key event. No state: the bits of the event and the one rule that reads them.
pub struct KeyFlags;

impl KeyFlags {
    /// The key went up (clear: it went down).
    pub const RELEASE: u32 = 1;
    /// The press repeats (the key is held and the firmware repeats it).
    pub const REPEAT: u32 = 2;

    /// The flags of a firmware key event: its flags word (`KeyEvent+0x10`) read with the device's bits (`[input.key_flags]`). A release is classified first: a clear
    /// press bit is a release whatever the other bits say; the repeat bit on a press is a repeat.
    pub fn classify(profile: &DeviceProfile, fw: u32) -> u32 {
        let bits = profile.key_flags;
        if fw >> bits.press & 1 == 0 {
            KeyFlags::RELEASE
        } else if fw >> bits.repeat & 1 != 0 {
            KeyFlags::REPEAT
        } else {
            0
        }
    }
}
