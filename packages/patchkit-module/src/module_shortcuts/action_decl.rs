//! `ActionDecl`: one `dk_action_def` of a module (sdk/include/dk/platform/actions.h), read from the image and checked.

use crate::error::*;
use crate::image_reader::ImageReader;
use dkheader::{ActionItem, action_kind};

/// Bytes of the version 1 entry on the ColdFire (`sizeof(dk_action_def)`) and the offset of each field: `[limits.format]` of sdk/decl, which the header `_Static_assert`s.
pub(super) const ACTION_ENTRY_BYTES: u32 = dkheader::ACTION_DEF_BYTES;
const ID: u32 = dkheader::ACTION_DEF_ID;
const LABEL: u32 = dkheader::ACTION_DEF_LABEL;
const KIND: u32 = dkheader::ACTION_DEF_KIND;
const MIN: u32 = dkheader::ACTION_DEF_MIN;
const MAX: u32 = dkheader::ACTION_DEF_MAX;
const ON: u32 = dkheader::ACTION_DEF_ON;
const OFF: u32 = dkheader::ACTION_DEF_OFF;
const SET: u32 = dkheader::ACTION_DEF_SET;
const ARG: u32 = dkheader::ACTION_DEF_ARG;

/// Characters of a label (the header field is 24 bytes with the NUL).
const LABEL_MAX: usize = 23;

/// What the action does and the callbacks that make it so (image offsets of functions).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Trigger { on: u32, off: Option<u32> },
    Value { min: i32, max: i32, set: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDecl {
    id: String,
    label: String,
    kind: ActionKind,
    arg: Option<u32>,
    at: u32,
}

impl ActionDecl {
    /// The entry at image offset `at`.
    pub(super) fn read(r: &ImageReader, at: u32) -> Result<ActionDecl> {
        let id = r.string(at + ID, "an action id")?;
        let who = format!("action {id:?}");
        let id_ok = !id.is_empty()
            && id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_');
        if !id_ok {
            return Err(err!(
                "{who}: use lower-case ascii letters, digits, `-` and `_` in the id"
            ));
        }
        let label = r.string(at + LABEL, &format!("{who} label"))?;
        if !(1..=LABEL_MAX).contains(&label.len())
            || !label.bytes().all(|c| (0x20..=0x7e).contains(&c))
        {
            return Err(err!(
                "{who}: label: 1 to {LABEL_MAX} characters from space to tilde"
            ));
        }
        let function = |field: u32, name: &str| r.function(at + field, &format!("{who} {name}"));
        let on = function(ON, "on")?;
        let off = function(OFF, "off")?;
        let set = function(SET, "set")?;
        let min = r.plain(at + MIN, &format!("{who} min"))? as i32;
        let max = r.plain(at + MAX, &format!("{who} max"))? as i32;
        let kind = match r.plain(at + KIND, &format!("{who} kind"))? {
            k if k == u32::from(action_kind::TRIGGER) => {
                let on = on.ok_or_else(|| err!("{who}: a trigger needs `on`"))?;
                if set.is_some() || min != 0 || max != 0 {
                    return Err(err!("{who}: a trigger has no `set`, `min` or `max`"));
                }
                ActionKind::Trigger { on, off }
            }
            k if k == u32::from(action_kind::VALUE) => {
                let set = set.ok_or_else(|| err!("{who}: a value needs `set`"))?;
                if on.is_some() || off.is_some() {
                    return Err(err!("{who}: a value has no `on` or `off`"));
                }
                if min >= max {
                    return Err(err!("{who}: min {min} is not below max {max}"));
                }
                ActionKind::Value { min, max, set }
            }
            k => {
                return Err(err!(
                    "{who}: kind {k} is neither DK_ACTION_TRIGGER nor DK_ACTION_VALUE"
                ));
            }
        };
        let arg = r.pointer(at + ARG, &format!("{who} arg"))?;
        Ok(ActionDecl {
            id,
            label,
            kind,
            arg,
            at,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn label(&self) -> &str {
        &self.label
    }
    pub fn kind(&self) -> ActionKind {
        self.kind
    }
    /// The image offset of the `arg` pointer's target, `None` when the action has no `arg`.
    pub fn arg(&self) -> Option<u32> {
        self.arg
    }
    /// The image offset of the entry.
    pub fn at(&self) -> u32 {
        self.at
    }

    /// The header item of the action.
    pub(super) fn item(&self) -> Result<ActionItem> {
        let (kind, min, max) = match self.kind {
            ActionKind::Trigger { .. } => (action_kind::TRIGGER, 0, 0),
            ActionKind::Value { min, max, .. } => (action_kind::VALUE, min, max),
        };
        ActionItem::new(
            dkheader::name_hash(&self.id),
            self.at,
            &self.label,
            kind,
            min,
            max,
        )
        .ok_or_else(|| err!("action {:?}: the header refuses its label", self.id))
    }
}
