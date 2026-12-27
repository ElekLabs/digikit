//! `Source`: what controls a target, as the bindings code sees it: a kind and four bytes. It does not know what a key or a CC is; the input service of that kind reads the bytes. The same
//! four bytes are what a module declares in `dk_binding_def` and what `BindingRow::source` carries.

use dkrt_abi::binding::SourceKind;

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
