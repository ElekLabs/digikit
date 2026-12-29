//! `Source`: what controls a target, as the bindings code sees it: a kind and four bytes. It does not know what a key or a CC is; the input service of that kind reads the bytes. The same
//! four bytes are what a module declares in `dk_binding_def` and what `BindingRow::source` carries.

use dkrt_abi::binding::SourceKind;
use dkrt_sdk::binding_keys;

/// A kind and its four bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Source {
    kind: SourceKind,
    code: [u8; 4],
}

impl Source {
    pub(crate) const fn new(kind: SourceKind, code: [u8; 4]) -> Source {
        Source { kind, code }
    }

    pub(crate) fn kind(&self) -> SourceKind {
        self.kind
    }

    pub(crate) fn code(&self) -> [u8; 4] {
        self.code
    }
}

/// Are these four bytes keys a user's binding can have: a hold key and a press key or key group, each a big-endian half (`dkrt_sdk::binding_keys`)? A module's default may
/// have no hold; keys of the user's without one would never fire.
pub(crate) fn user_keys(code: [u8; 4]) -> bool {
    let hold = u16::from_be_bytes([code[0], code[1]]);
    let press = u16::from_be_bytes([code[2], code[3]]);
    hold != 0 && binding_keys::check(hold, press).is_ok()
}
