//! `BindingDecl`: one `dk_binding_def` of a module (sdk/include/dk/platform/bindings.h), read from the image and checked: a source (a kind and its four bytes) that controls a target, the
//! action of the module the binding names.

use crate::error::*;
use crate::image_reader::ImageReader;
use crate::sdkgen::{KEY_GROUP_BASE, key_group_order, key_order};
use dkrt_sdk::shortcuts::binding_source;

/// Bytes of the version 1 entry on the ColdFire (`sizeof(dk_binding_def)`) and the offset of each field.
pub(super) const BINDING_ENTRY_BYTES: u32 = dkrt_sdk::shortcuts::BINDING_DEF_BYTES;
const TARGET: u32 = dkrt_sdk::shortcuts::BINDING_DEF_TARGET;
const SOURCE: u32 = dkrt_sdk::shortcuts::BINDING_DEF_SOURCE;
const KEY_HOLD: u32 = dkrt_sdk::shortcuts::BINDING_DEF_KEY_HOLD;
const NUMBER: u32 = dkrt_sdk::shortcuts::BINDING_DEF_NUMBER;
const _: () =
    assert!(dkrt_sdk::shortcuts::BINDING_DEF_KEY_PRESS == KEY_HOLD + 2 && NUMBER == KEY_HOLD);

/// The largest number of a CC or a note, and of an NRPN.
const MIDI_MAX: u16 = 127;
const NRPN_MAX: u16 = 16383;

/// What controls the target: the source kind and its four bytes (`hold` and `press`, both big-endian, for a key; the number, big-endian, then two zero bytes, for a MIDI source).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Key { hold: u16, press: u16 },
    Cc(u16),
    Nrpn(u16),
    Note(u16),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingDecl {
    target: String,
    source: Source,
    at: u32,
}

impl BindingDecl {
    pub(super) fn read(r: &ImageReader, at: u32) -> Result<BindingDecl> {
        let target = r.string(at + TARGET, "a binding's target")?;
        let who = format!("binding of action {target:?}");
        // the kind is the first byte of its word; a key's two halves, and the number of the other sources, are one word of the entry
        let source = match (r.word(at + SOURCE, &who)? >> 24) as u8 {
            binding_source::KEY => {
                let word = r.word(at + KEY_HOLD, &who)?;
                let (hold, press) = ((word >> 16) as u16, word as u16);
                check_key(&who, hold, press)?;
                Source::Key { hold, press }
            }
            binding_source::CC => Source::Cc(number(r, at, &who, MIDI_MAX, "a CC")?),
            binding_source::NRPN => Source::Nrpn(number(r, at, &who, NRPN_MAX, "an NRPN")?),
            binding_source::NOTE => Source::Note(number(r, at, &who, MIDI_MAX, "a note")?),
            other => {
                return Err(err!(
                    "{who}: source {other} is no binding source (DK_SOURCE_*)"
                ));
            }
        };
        Ok(BindingDecl { target, source, at })
    }

    /// The id of the action the source controls.
    pub fn target(&self) -> &str {
        &self.target
    }
    pub fn source(&self) -> Source {
        self.source
    }
    /// The hold and press keys when the source is a key.
    pub fn keys(&self) -> Option<(u16, u16)> {
        match self.source {
            Source::Key { hold, press } => Some((hold, press)),
            _ => None,
        }
    }
    pub fn at(&self) -> u32 {
        self.at
    }
}

fn number(r: &ImageReader, at: u32, who: &str, max: u16, what: &str) -> Result<u16> {
    let n = (r.word(at + NUMBER, who)? >> 16) as u16;
    if n > max {
        return Err(err!("{who}: {n} is not {what} number (0 to {max})"));
    }
    Ok(n)
}

/// A hold of 0 is no hold; a hold that is set is a logical key. The press is a logical key or a key group, and not the hold.
fn check_key(who: &str, hold: u16, press: u16) -> Result<()> {
    let keys = key_order().len() as u32;
    let groups = key_group_order().len() as u32;
    let is_key = |v: u16| (1..=keys).contains(&u32::from(v));
    let is_group = |v: u16| (KEY_GROUP_BASE + 1..=KEY_GROUP_BASE + groups).contains(&u32::from(v));
    if hold != 0 && !is_key(hold) {
        return Err(err!(
            "{who}: hold {hold} is not a logical key (DK_KEY_*, 1 to {keys}) or 0"
        ));
    }
    if !is_key(press) && !is_group(press) {
        return Err(err!(
            "{who}: press {press} is neither a logical key nor a key group (DK_KEYGROUP_*)"
        ));
    }
    if hold == press {
        return Err(err!("{who}: the hold key is also the press key"));
    }
    Ok(())
}
