//! The `dk_focus_*` functions of focus.h for C that runs on the host (include/dk_focus_host.h): the real glue over a block clock the test sets. A refusal is a bug of the test and stops it.
//! A 64-bit host's `Focus` is larger than the words the generated header reserves, so C that calls `dk_focus_init` builds with a larger `DK_FOCUS_WORDS`.
mod host;

pub use host::HostedFocus;
