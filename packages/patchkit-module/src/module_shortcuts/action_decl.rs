//! `ActionDecl`: one `dk_action_def` of a module (sdk/include/dk/platform/actions.h), read from the image and checked.

use crate::error::*;
use crate::image_reader::ImageReader;
use dkrt_sdk::shortcuts::{self, action_kind};

/// Bytes of the version 1 entry on the ColdFire (before `scope`): the least an entry has. The offset of each field is `[limits.module_shortcuts]` of sdk/decl, which the header `_Static_assert`s.
pub(super) const ACTION_ENTRY_BYTES: u32 = shortcuts::ACTION_DEF_BYTES_V1;
const ID: u32 = shortcuts::ACTION_DEF_ID;
const LABEL: u32 = shortcuts::ACTION_DEF_LABEL;
const KIND: u32 = shortcuts::ACTION_DEF_KIND;
const MIN: u32 = shortcuts::ACTION_DEF_MIN;
const MAX: u32 = shortcuts::ACTION_DEF_MAX;
const ON: u32 = shortcuts::ACTION_DEF_ON;
const OFF: u32 = shortcuts::ACTION_DEF_OFF;
const SET: u32 = shortcuts::ACTION_DEF_SET;
const ARG: u32 = shortcuts::ACTION_DEF_ARG;
const SCOPE: u32 = shortcuts::ACTION_DEF_SCOPE;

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
    /// The `id` of the page the action applies to; `None` for a global action (also an entry of version 1, which has no `scope`).
    scope: Option<String>,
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
        let scope = Self::read_scope(r, at, &who)?;
        Ok(ActionDecl {
            id,
            label,
            kind,
            arg,
            scope,
            at,
        })
    }

    /// The `scope` of the entry at `at`: the text of the page id it names, which must be a string of the module; null, and an entry too short to have the field (version 1), are global.
    fn read_scope(r: &ImageReader, at: u32, who: &str) -> Result<Option<String>> {
        let size = r.plain(at, &format!("{who} size"))?;
        let what = format!("{who} scope");
        if size < SCOPE + 4 || r.target(at + SCOPE, &what)?.is_none() {
            return Ok(None);
        }
        let scope = r.string(at + SCOPE, &what)?;
        if scope.is_empty() {
            return Err(err!(
                "{who}: scope is empty: name a page id, or leave it NULL"
            ));
        }
        Ok(Some(scope))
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
    /// The `id` of the page the action is for, `None` for a global action.
    pub fn scope(&self) -> Option<&str> {
        self.scope.as_deref()
    }
    /// The image offset of the entry.
    pub fn at(&self) -> u32 {
        self.at
    }
}
