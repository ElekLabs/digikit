//! `PackageHooks`: what the resident core calls on the system package (docs/plans/resident-core-and-system-package.md, section 2).
//!
//! One typed entry per crossing from the resident core into the package, grouped by the owner the resident code belongs to. An entry the package does not give
//! is `None`: the resident core keeps a defined default for it (`hooks.rs` of the runtime crate), so a core with no package still boots, serves the upload
//! commands it owns and writes the hang record. The entries are plain `extern "C"` function pointers with integers, pointers and `repr(C)` records, so a table
//! can come from another artifact. The resident core holds the installed table and gives each entry a typed caller; no resident file names the package.
//!
//! The table is not part of the service ABI (`SVC_ABI`): a service never sees it.

use dkrt_sdk::{DkrtFitOut, DkrtFx, DkrtLive, DkrtModuleHeader, DkrtPool, DkrtScan};

/// `CommandHooks::flags` answer for a command the package does not own.
pub const CMD_NONE: u32 = u32::MAX;
/// `DiagHooks::attribute` answer when no module is behind the site.
pub const NO_MODULE: u32 = u32::MAX;

/// The phases of `TickHooks::tick`: the three of the services (`service::tick_phase`: early, late, last) and the package's other work of the UI-loop pass. The
/// resident core runs its own steps between them, in the order of `dkrt_tick`.
pub mod tick_phase {
    /// The services' tick phases (`ServiceTable::tick`).
    pub use crate::service::tick_phase::{EARLY, LAST, LATE};
    /// The queued live job and the settings reload poll.
    pub const POLL_JOB: u32 = 3;
    /// The DSP link pump and the package manager's DSP step.
    pub const POLL_DSP: u32 = 4;
    /// The module files' jobs.
    pub const FILES: u32 = 5;
    /// The `tick` of every loaded module.
    pub const MODULES: u32 = 6;
}

/// What a module's slot adds to its listing entry (`dkrt_module`): the size of its DSP part and its context.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ModuleExtra {
    pub dsp_size: u32,
    pub ctx: u32,
}

/// The DSP area as the health snapshot and the status report read it (`DiagHooks::dsp_area`).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct DspArea {
    pub total: u32,
    pub free: u32,
    pub largest: u32,
    /// `STATE_*` of the DSP loader.
    pub state: u32,
}

/// The boot (`boot::run` through `BootEnv`): the steps that reach the loader and the package manager.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BootHooks {
    /// A safe boot: the package loads nothing and the installer writes nothing.
    pub safe: Option<unsafe extern "C" fn()>,
    /// Read the file of each module of the selection and keep its header table. The head record (a `sel::Record`), the first path of the tail (the tail's paths follow each other
    /// `SEL_PATH` bytes apart; null: none) and the number of paths the boot loads, which may be more than the record holds.
    pub read_tables: Option<unsafe extern "C" fn(rec: *const u8, tail: *const u8, count: u32)>,
    /// Search the card for the providers the selection `count` modules long needs.
    pub find_providers: Option<unsafe extern "C" fn(count: u32)>,
    /// The package manager's load of the selection: the arguments of `read_tables`.
    pub load: Option<unsafe extern "C" fn(rec: *const u8, tail: *const u8, count: u32)>,
}

/// The UI-loop pass.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TickHooks {
    /// One `tick_phase`.
    pub tick: Option<unsafe extern "C" fn(phase: u32)>,
}

/// The upload commands the package owns (`transport.rs`): its built-in ones and those a module registered.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CommandHooks {
    /// The flags of a built-in command of the package (`NOLOG`, `BIG`, `STORE` of `transport.rs`), `CMD_NONE` for any other command.
    pub flags: Option<unsafe extern "C" fn(cmd: u32) -> u32>,
    /// Did a module register `cmd`?
    pub registered: Option<unsafe extern "C" fn(cmd: u32) -> bool>,
    /// Run the built-in command `cmd` of the package: the request number, the transport buffer, the body and its length; what its handler returns.
    pub run: Option<
        unsafe extern "C" fn(cmd: u32, seq: u32, buf: *mut u8, body: *const u8, blen: u32) -> i32,
    >,
    /// Run the command a module registered, with `out` the reply body: the length written (0 or more) or a negative status (`E_BUSY` while its module is reloaded,
    /// `E_PROTO` when no module registered it).
    pub run_registered: Option<
        unsafe extern "C" fn(cmd: u32, seq: u32, body: *const u8, blen: u32, out: *mut u8) -> i32,
    >,
}

/// What the resident exports to modules and the menu read of the loaded modules (`api.rs`, `watch.rs`, `report.rs`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ModuleHooks {
    /// The record index of a module context: 0 or more; `E_CONTRACT` for a pointer that is not the live context of a content module.
    pub ctx_owner: Option<unsafe extern "C" fn(ctx: usize) -> i32>,
    /// `dkrt_load`: the module file `path` (NUL-terminated), 0 or a negative code.
    pub load_file: Option<unsafe extern "C" fn(path: *const u8) -> i32>,
    /// Read the DSP size and the context of the module with record index `i`.
    pub read_extra: Option<unsafe extern "C" fn(i: u32, out: *mut ModuleExtra)>,
    /// Removed (E1 step 4: the effects of a module are the fx service's `Describe` words in the MODULES reply): the word stays, always null; `dkrt_fx` answers `E_NOT_FOUND`.
    pub fx_entry: Option<unsafe extern "C" fn(index: u32, out: *mut DkrtFx) -> i32>,
    /// `dkrt_module_header`: read the header fields of the `.dkm` at store sector `first`.
    pub read_header: Option<unsafe extern "C" fn(first: u32, out: *mut DkrtModuleHeader) -> i32>,
    /// Does the module with record index `i` have a `tick`?
    pub has_tick: Option<unsafe extern "C" fn(i: u32) -> bool>,
    /// Removed (E1 step 4: `dk_debug_setup` takes any run-time type of the profile, and the host checks that a module has loaded it from the MODULES reply): the word stays, always null.
    pub machine_type_loaded: Option<unsafe extern "C" fn(ty: u32) -> bool>,
}

/// The exports the DIGIKIT menu calls (`dkrt_scan` and friends): the resident core keeps a symbol for each and calls through these.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MenuHooks {
    pub scan: Option<unsafe extern "C" fn(out: *mut DkrtScan, max: u32) -> i32>,
    pub scan_reads: Option<unsafe extern "C" fn() -> u32>,
    pub fit: Option<
        unsafe extern "C" fn(
            entries: *const DkrtScan,
            n: u32,
            ticked: *const u8,
            out: *mut DkrtFitOut,
        ) -> i32,
    >,
    pub capacity: Option<unsafe extern "C" fn(out: *mut DkrtPool, start: u32, max: u32) -> u32>,
    pub live: Option<unsafe extern "C" fn(op: u32, path: *const u8) -> i32>,
    pub live_state: Option<unsafe extern "C" fn(out: *mut DkrtLive)>,
}

/// The diagnostics: the hang watch, the health snapshot and the DSP stats window.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DiagHooks {
    /// Publish a full set of DSP diagnostics words (`DIAG_WORDS` of them) to the services.
    pub publish_words: Option<unsafe extern "C" fn(words: *const u32)>,
    /// The module behind the fault site `site` with call offset `off`, `NO_MODULE` for none.
    pub attribute: Option<unsafe extern "C" fn(site: u32, off: u32) -> u32>,
    /// The DSP area: total, free, largest block and the loader's state.
    pub dsp_area: Option<unsafe extern "C" fn(out: *mut DspArea)>,
    /// The owner of the span channel is gone: the DSP stops counting and the stats feed is unhooked.
    pub dsp_stats_owner_gone: Option<unsafe extern "C" fn()>,
}

/// The settings broker's reads of the package: which module is in its `init`, the settings reload and the overlay a service sets.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SettingsHooks {
    /// Is the module file with record index `owner` inside its `init`?
    pub in_init: Option<unsafe extern "C" fn(owner: u32) -> bool>,
    /// The module with record index `rec` opened its settings: a change of what it reads reloads it.
    pub opened: Option<unsafe extern "C" fn(rec: u32)>,
    /// The overlay's value of `key` for the module `id` into `buf`: the length, or a negative code; `NO_OVERLAY` when the overlay has no say.
    pub overlay_get: Option<
        unsafe extern "C" fn(
            id: *const u8,
            id_len: u32,
            key: *const u8,
            key_len: u32,
            buf: *mut u8,
            cap: u32,
        ) -> i32,
    >,
    /// The overlay takes a put: 0, or the refusal.
    pub overlay_put: Option<
        unsafe extern "C" fn(
            id: *const u8,
            id_len: u32,
            key: *const u8,
            key_len: u32,
            value: *const u8,
            len: u32,
        ) -> i32,
    >,
    /// The overlay takes a remove: 0, or the refusal.
    pub overlay_remove: Option<
        unsafe extern "C" fn(id: *const u8, id_len: u32, key: *const u8, key_len: u32) -> i32,
    >,
}

/// `overlay_get` answer when the overlay does not hold the key: the broker reads its own record.
pub const NO_OVERLAY: i32 = i32::MIN;

/// The provider facet queries of `dkrt_service_query` (`resident_query.rs`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ProviderHooks {
    /// The address of the query function of `provider` at version `minimum` into `out`: 0, or a negative `E_*` code (then `out` is not written).
    pub query: Option<unsafe extern "C" fn(provider: u32, minimum: u32, out: *mut u32) -> i32>,
}

/// The first resident table minor whose package gives `PackageHooks::ui`. A package built against an older table has a shorter `PackageHooks`: the core does not read a
/// group the package predates (`hooks.rs` of the runtime crate), so the entry has its default there.
pub const UI_HOOKS_SINCE: u16 = 3;

/// The first resident table minor whose package has `UiHooks::record_name`: the `ui` group of an older package ends before it, so the core does not read the entry there.
pub const UI_RECORD_NAME_SINCE: u16 = 4;

/// The first resident table minor whose package has `UiHooks::text_page`. The hook is mandatory from here on: a package built against an older table has none, and the boot refuses it
/// (`hooks::install`: core-only, the reason in the log), so no text page can open half-wired on a device.
pub const UI_TEXT_PAGE_SINCE: u16 = 10;

/// The scroll of a text page (`DK_UI_TEXT_PAGE`), which core/ui keeps in a slot of its own menu record and the package works on (`dkrt_ui_text_*` of `abi.toml` are the core's thunks over these). The package keeps
/// no state of its own: the slot is passed on every call. Each entry checks the slot's size word (what `slot_bytes` answered is what core/ui writes) before it reads or writes the slot.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TextPageHooks {
    /// The bytes the page state needs, as this build sizes it: core/ui gives a text page that many and writes it in the slot's first word.
    pub slot_bytes: Option<unsafe extern "C" fn() -> u32>,
    /// Make the page in `slot`: 0, or `E_CONTRACT` for a null or too small slot (nothing is written then).
    pub init: Option<unsafe extern "C" fn(slot: *mut u8) -> i32>,
    /// The page is `count` rows and the screen holds `fit`; the top stays, kept valid.
    pub rows: Option<unsafe extern "C" fn(slot: *mut u8, count: u32, fit: u32)>,
    /// Back to the first row.
    pub to_top: Option<unsafe extern "C" fn(slot: *mut u8)>,
    /// The first row shown.
    pub top: Option<unsafe extern "C" fn(slot: *const u8) -> u32>,
    /// A firmware key at the block clock `now`: `UI_TEXT_UNHANDLED`, `UI_TEXT_MOVED` or `UI_TEXT_CONSUMED`.
    pub key: Option<unsafe extern "C" fn(slot: *mut u8, now: u32, key: u32, flags: u32) -> u32>,
    /// A turn of the level encoder by `delta` counts, `coarse` (non-zero) when it is pushed: the same answers.
    pub turn: Option<unsafe extern "C" fn(slot: *mut u8, now: u32, delta: i32, coarse: u32) -> u32>,
}

impl TextPageHooks {
    /// Is every entry given? A package whose table has the group (`UI_TEXT_PAGE_SINCE`) must have all of them.
    pub fn is_complete(&self) -> bool {
        self.slot_bytes.is_some()
            && self.init.is_some()
            && self.rows.is_some()
            && self.to_top.is_some()
            && self.top.is_some()
            && self.key.is_some()
            && self.turn.is_some()
    }
}

/// What `core/ui` asks of the package: the rows the DIGIKIT menu adds to the SETTINGS rebuild, the name of a record, and the scroll of a text page.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct UiHooks {
    /// Add the app's rows to the stock SETTINGS menu `menu` (the menu object the rebuild's hook gets). A null entry adds nothing: the stock menu stays as it is.
    pub settings_rows: Option<unsafe extern "C" fn(menu: *mut u8)>,
    /// The name of the loaded record `owner` (a module or a service file) into `out` (32 bytes, NUL padded): 0, or `E_NOT_FOUND` for a record that is not loaded. Appended with
    /// table minor `UI_RECORD_NAME_SINCE`.
    pub record_name: Option<unsafe extern "C" fn(owner: u32, out: *mut u8) -> i32>,
    /// The scroll of a text page. Appended with table minor `UI_TEXT_PAGE_SINCE`; mandatory from there (every entry given, or the boot refuses the package).
    pub text_page: TextPageHooks,
}

/// The first resident table minor whose package gives `PackageHooks::provider_command`.
pub const PROVIDER_COMMAND_SINCE: u16 = 11;
// a package cannot be built against a table that has no such group: the minor the group names is at most the table's own
const _: () = assert!(PROVIDER_COMMAND_SINCE <= crate::resident::RESIDENT_MINOR);

/// The provider commands of `dkrt_service_command` (`resident_query.rs`): the part of a service that may change it, beside the facet queries of `ProviderHooks`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ProviderCommandHooks {
    /// Run operation `op` of `provider` (at version `minimum`) on its owner with the request and into the reply: the length of the reply, or a negative `E_*` code (`E_MISSING`: the
    /// provider is not up, or has no command part; a provider's own `E_MISSING` is already `E_NOT_FOUND`).
    pub command: Option<
        unsafe extern "C" fn(
            provider: u32,
            minimum: u32,
            op: u32,
            request: *const u8,
            request_size: u32,
            reply: *mut u8,
            reply_size: u32,
        ) -> i32,
    >,
}

/// Every crossing from the resident core into the system package, by owner.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PackageHooks {
    pub boot: BootHooks,
    pub tick: TickHooks,
    pub command: CommandHooks,
    pub module: ModuleHooks,
    pub menu: MenuHooks,
    pub diag: DiagHooks,
    pub settings: SettingsHooks,
    pub provider: ProviderHooks,
    /// Appended with table minor `UI_HOOKS_SINCE`.
    pub ui: UiHooks,
    /// Appended with table minor `PROVIDER_COMMAND_SINCE`.
    pub provider_command: ProviderCommandHooks,
}
