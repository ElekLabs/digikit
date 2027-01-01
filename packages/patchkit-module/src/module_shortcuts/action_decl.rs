//! `ActionDecl`: one `dk_action_def` of a module (sdk/include/dk/platform/actions.h), read from the image and checked.

use crate::error::*;
use crate::image_reader::ImageReader;
use dkrt_sdk::shortcuts::{self, action_kind};
use module_tables::Entry;

/// Bytes of the version 1 entry on the ColdFire (before `scope`): the least an entry has. The offset of each field is `[limits.module_shortcuts]` of sdk/decl, which the header `_Static_assert`s.
pub(super) const ACTION_ENTRY_BYTES: u32 = shortcuts::ACTION_DEF_BYTES_V1;
const ID: u32 = shortcuts::ACTION_DEF_ID;
const LABEL: u32 = shortcuts::ACTION_DEF_LABEL;
const KIND: u32 = shortcuts::ACTION_DEF_KIND;
const COUNT: u32 = shortcuts::ACTION_DEF_COUNT;
const RESERVED_B: u32 = shortcuts::ACTION_DEF_RESERVED_B;
const ON: u32 = shortcuts::ACTION_DEF_ON;
const OFF: u32 = shortcuts::ACTION_DEF_OFF;
const RESERVED_C: u32 = shortcuts::ACTION_DEF_RESERVED_C;
const ARG: u32 = shortcuts::ACTION_DEF_ARG;
const SCOPE: u32 = shortcuts::ACTION_DEF_SCOPE;

/// Characters of a label (the header field is 24 bytes with the NUL).
const LABEL_MAX: usize = 23;

/// The callbacks of an action (image offsets of functions): every action is a trigger, a value goes through a parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub on: u32,
    pub off: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDecl {
    id: String,
    label: String,
    /// 0 or 1: a plain action; n: the action has the numbers 0 to n - 1.
    count: u32,
    trigger: Trigger,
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
        let function =
            |field: u32, name: &str| match r.function(at + field, &format!("{who} {name}"))? {
                // the loader refuses it, so such a module would not load
                Some(at) if at % 2 != 0 => Err(err!("{who} {name} is at an odd address")),
                found => Ok(found),
            };
        let on = function(ON, "on")?;
        let off = function(OFF, "off")?;
        // the three fields a value action used: refused, so a module written for them is told, not packed with a callback that never runs
        let kind = r.plain(at + KIND, &format!("{who} kind"))?;
        if kind != u32::from(action_kind::TRIGGER) {
            return Err(err!(
                "{who}: kind {kind} is not DK_ACTION_TRIGGER: an action has no value, declare a parameter for one"
            ));
        }
        let count = r.plain(at + COUNT, &format!("{who} count"))?;
        if r.plain(at + RESERVED_B, &format!("{who} reserved_b"))? != 0 {
            return Err(err!("{who}: reserved_b is reserved: leave it 0"));
        }
        // a pointer in the reserved word (the old `set`) carries a relocation, so it is read as one
        if r.target(at + RESERVED_C, &format!("{who} reserved_c"))?
            .is_some()
        {
            return Err(err!("{who}: reserved_c is reserved: leave it NULL"));
        }
        let on = on.ok_or_else(|| err!("{who}: a trigger needs `on`"))?;
        let trigger = Trigger { on, off };
        let arg = r.target(at + ARG, &format!("{who} arg"))?;
        let scope = Self::read_scope(r, at, &who)?;
        Ok(ActionDecl {
            id,
            label,
            count,
            trigger,
            arg,
            scope,
            at,
        })
    }

    /// The `scope` of the entry at `at`: the text of the page id it names, which must be a string of the module; null, and an entry too short to have the field (version 1), are global.
    fn read_scope(r: &ImageReader, at: u32, who: &str) -> Result<Option<String>> {
        let entry = Entry::read(r.memory(), at)
            .map_err(|f| ImageReader::refusal(f, &format!("{who} size")))?;
        let what = format!("{who} scope");
        if !entry.has(SCOPE) || r.target(at + SCOPE, &what)?.is_none() {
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
    /// How many numbers the action has; 0 or 1 is a plain action.
    pub fn count(&self) -> u32 {
        self.count
    }
    pub fn trigger(&self) -> Trigger {
        self.trigger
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
