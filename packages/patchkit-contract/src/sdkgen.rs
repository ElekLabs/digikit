//! The module contract (`sdk/decl`): the major version numbers and the log kinds of the digikit runtime, and the numbers of the
//! SysEx protocol. `patchkit gen` writes the Rust constants of the runtime and the Python table of `tools/device/dklog.py` from it,
//! the protocol numbers for the Python and Rust hosts, and `gen --check` keeps them current.

use crate::declaration_feature::DeclarationFeature;
use crate::error::*;
use dkdecl::chunk::chunks;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write;

mod c_imports;
pub use dkdecl as decl;
mod gen_sdk;
mod import_doc;
mod import_table;
mod proto;
pub mod split;
use proto::proto_consts;

mod surface;

/// The files in the owned folders below `root` that are not in `emitted` (paths relative to `root`), sorted: a dropped provider or concept leaves one.
pub fn orphans(root: &std::path::Path, emitted: &[String]) -> Vec<String> {
    let mut v = vec![];
    for dir in surface::owned_dirs(root) {
        let dir = dir.as_str();
        let Ok(rd) = std::fs::read_dir(root.join(dir)) else {
            continue;
        };
        for e in rd.flatten() {
            if e.path().is_file() {
                let rel = format!("{dir}/{}", e.file_name().to_string_lossy());
                if !emitted.contains(&rel) && !surface::OTHER_GENERATORS.contains(&rel.as_str()) {
                    v.push(rel);
                }
            }
        }
    }
    v.sort();
    v
}

/// The contract folder, relative to the repository root.
pub const SOURCE: &str = decl::DIR;
/// The generated Rust barrel of the SDK crate (the files of its concepts are in `gen_sdk/`), relative to the repository root.
pub const RUST_OUT: &str = "runtime/core/sdk/src/gen_sdk.rs";
/// The generated Python file, relative to the repository root.
pub const PY_OUT: &str = "tools/device/dklog_kinds.py";
/// The generated SHARC+ include of the machine contract, relative to the repository root.
pub const INC_OUT: &str = "sdk/dsp/contract/dk_machine.inc";
/// The generated SHARC+ include of the FX contract, relative to the repository root.
pub const FX_INC_OUT: &str = "sdk/dsp/contract/dk_fx.inc";
/// The generated C header of the machine contract's numbers, relative to the repository root.
pub const C_MACHINE_OUT: &str = "sdk/include/dk/machines/gen/machine_consts.h";
/// The generated C header of the FX contract's numbers, relative to the repository root.
pub const C_FX_OUT: &str = "sdk/include/dk/fx/gen/fx_consts.h";
/// The generated C header of the machine contract's structs and entry points, relative to the repository root.
pub const C_MACHINE_VIEW_OUT: &str = "sdk/include/dk/machines/gen/machine.h";
/// The generated C header of the FX contract's structs and entry point, relative to the repository root.
pub const C_FX_VIEW_OUT: &str = "sdk/include/dk/fx/gen/fx.h";
/// The generated C header of the service imports (`[[import]]` with `service`): it includes the header of each service (`imports/`), relative to the repository root.
pub const C_IMPORTS_OUT: &str = "sdk/include/dk/shared/imports.h";
/// The constants of `[input] consts`: the public header.
pub const C_INPUT_CONSTS_OUT: &str = "sdk/include/dk/input/gen/input_consts.h";
/// The constants of `[knob_box] consts`: the public header.
pub const C_KNOB_BOX_OUT: &str = "sdk/include/dk/ui/gen/knob_box.h";
/// The numbers of `[focus]`: the data header that <dk/ui/controls/focus.h> includes.
pub const C_FOCUS_CONSTS_OUT: &str = "sdk/include/dk/ui/gen/focus_consts.h";
/// The constants of `[page] consts`: the public header.
pub const C_PAGE_CONSTS_OUT: &str = "sdk/include/dk/page/gen/page_consts.h";
/// The generated C header of the format limits, relative to the repository root.
pub const C_LIMITS_OUT: &str = "sdk/include/dk/shared/limits.h";
/// The generated C lookups of the module type and category words, relative to the repository root.
pub const C_MODULE_WORDS_OUT: &str = "sdk/include/dk/shared/module_words.h";
/// The module types and categories with their words, for the TypeScript clients.
pub const TS_MODULE_WORDS_OUT: &str = "packages/dk-session/src/gen_module_words.ts";
/// The generated C header of the status codes (`DK_E_*`), relative to the repository root.
pub const C_STATUS_OUT: &str = "sdk/include/dk/core/status.h";
/// The generated C header of the record kinds, relative to the repository root.
pub const C_RECORDS_OUT: &str = "sdk/include/dk/shared/records.h";
/// The runtime log kinds (`[[log.kind]]`) as C `#define`s, for code that logs through `dk_log_event`.
pub const C_LOG_KINDS_OUT: &str = "sdk/include/dk/shared/log_kinds.h";
/// The logical key names of the device files (`[input.keys]`), written by `devgen::keys_h`.
pub const C_KEYS_OUT: &str = "sdk/include/dk/shared/keys.h";
/// What the panels print where that is not the logical name (`[input.key_labels]`), written by `devgen::key_labels_h`.
pub const C_KEY_LABELS_OUT: &str = "sdk/include/dk/shared/key_labels.h";
/// The generated C header of the sample pool numbers, relative to the repository root.
pub const C_SAMPLE_OUT: &str = "sdk/include/dk/sample/gen/sample.h";
/// The generated SHARC+ include of the sample pool record layout, relative to the repository root.
pub const SAMPLE_INC_OUT: &str = "sdk/dsp/contract/dk_sample_pool.inc";
/// The generated slot offsets of the hook stubs (`[dsp.slots]`).
pub const STUB_INC_OUT: &str = "sdk/dsp/contract/dk_stub.inc";
pub const IMAGE_SLOTS_OUT: &str = "sdk/dsp/contract/dk_image_slots.inc";
/// The generated words of `[dsp.reply]` for DSP code (the writer is the hand-written `dk_reply.inc` beside it).
pub const REPLY_INC_OUT: &str = "sdk/dsp/contract/dk_reply_words.inc";
/// The same layout for ColdFire C (core/dsp-link's reader, the probe tool).
pub const REPLY_C_OUT: &str = "sdk/include/dk/platform/gen/reply_words.h";
/// The same layout for Rust (`dkrt_sdk::reply`).
pub const REPLY_RS_OUT: &str = "runtime/core/sdk/src/gen_reply.rs";
/// The same layout for the TypeScript rig kit.
pub const REPLY_TS_OUT: &str = "packages/sharc-rig-kit/src/gen_reply.ts";
/// The record bytes of the same layout for the Python device tools.
pub const REPLY_JSON_OUT: &str = "tools/patchkit/gen_reply_words.json";
/// The generated register classes of the DSP contract for the rules check of `dksharc`, relative to the repository root.
pub const RULES_RS_OUT: &str = "packages/dksharc/src/rules_table.rs";
/// The generated document of the DSP register contract, relative to the repository root.
pub const REGISTERS_MD_OUT: &str = "sdk/dsp/REGISTERS.md";
/// The generated Rust format limits of the `.dkm` loader (re-exported by `dkheader`), relative to the repository root.
pub const LIMITS_RS_OUT: &str = "packages/dkheader/src/gen_limits.rs";
/// The generated room of the runtime's row table, relative to the repository root.
pub const SERVICES_RS_OUT: &str = "runtime/core/src/rs/src/package/gen_services.rs";
/// The generated hash of the `dkrt-abi` boundary files (`SVC_ABI`, docs/plans/runtime-and-services.md section 13.2), relative to the repository root.
pub const SVC_ABI_OUT: &str = "runtime/core/abi/src/gen_svc_abi.rs";
/// The generated imports of the platform-table verbs (`[[core_table]]`), appended to `core_imports!`; part of the service ABI hash.
pub const CORE_TABLES_OUT: &str = "runtime/core/abi/src/gen_core_tables.rs";
/// The generated Python package of the protocol numbers (a file per message family and the barrel `__init__.py`), relative to the repository root.
pub const PROTO_PY_DIR: &str = "tools/device/dkproto";
/// The generated Rust module of the protocol numbers of the host client (`<dir>/<family>.rs` and the barrel `<dir>.rs`), relative to the repository root.
pub const PROTO_RS_DIR: &str = "packages/dkupload/src/gen_proto";
/// The generated TypeScript folder of the protocol numbers (the web and desktop client; `<dir>/<family>.ts` and the barrel `<dir>.ts`), relative to the repository root.
pub const PROTO_TS_DIR: &str = "packages/dk-session/src/gen_proto";
/// The generated Rust numbers of the bulk link (`[protocol.bulk]`), relative to the repository root.
pub const BULK_RS_OUT: &str = "packages/dkbulk/src/gen_bulk.rs";
/// The generated TypeScript numbers of the bulk link.
pub const BULK_TS_OUT: &str = "packages/dk-session/src/gen_bulk.ts";

/// The first line of every generated file. It still names the old `sdk/sdk.toml`: the header of `gen_core_tables.rs` is in `SVC_ABI`'s hash, so rewording it changes the
/// ABI word of every service file; reword it together with the next change of that hash.
const HEADER: &str = "Generated by `patchkit gen` from sdk/sdk.toml. Do not edit.";
const LEVELS: [&str; 5] = ["error", "warn", "info", "debug", "trace"];
const PY_WIDTH: usize = 88;
/// Prettier's `printWidth` (the generated TypeScript must stay unchanged by `prettier --write`).
const TS_WIDTH: usize = 120;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sdk {
    runtime: Runtime,
    declaration_tables: DeclarationTables,
    declaration_features: DeclarationFeatureFloors,
    keys: KeysToml,
    input: InputToml,
    machine: Machine,
    fx: Fx,
    log: Log,
    spans: Spans,
    protocol: Protocol,
    limits: LimitsSection,
    format: FormatLayout,
    core_pool: Vec<CorePoolDecl>,
    records: Records,
    service: Vec<ServiceDecl>,
    settings: Settings,
    load: Load,
    sample: SampleToml,
    handle: Handle,
    import: Vec<Import>,
    page: PageToml,
    knob_box: KnobBoxToml,
    focus: FocusToml,
    dsp: DspToml,
    core_table: Vec<CoreTableVerb>,
}
/// `[[core_table]]`: one platform-table verb of `CoreApi` as the import of a service file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CoreTableVerb {
    /// The import's name (`dkc_table_add`).
    name: String,
    /// The arguments as `core_imports.rs` writes them (`handle: u32, row: *const u8, len: u32`).
    args: String,
    /// The result type (`i32`).
    ret: String,
    doc: String,
}
/// `[dsp]` of `sdk/decl`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DspToml {
    registers: DspRegisters,
    slots: DspSlots,
    reply: crate::reply_layout::ReplyLayout,
}
/// `[dsp.slots]`: the slot block of core/dsp-link that the hook stubs of the image read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DspSlots {
    /// Words of the block (`DK_SLOTS`).
    words: u32,
    /// The slots the service contract states, in index order (`DK_SLOT_<NAME>` is the byte offset 4 * index).
    names: Vec<String>,
    /// The slots only flashed code reads; their indexes follow `names`, and their offsets are not in the service ABI.
    image: Vec<String>,
}

impl DspSlots {
    /// Every slot name in index order.
    fn all(&self) -> impl Iterator<Item = &String> {
        self.names.iter().chain(&self.image)
    }
}
/// `[dsp.registers]`: the register contract of module DSP code. Entries are names (`B3`), ranges (`R0-R15`) or groups (`MR`, `ASTAT`, `STKY`, `LCNTR`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DspRegisters {
    clobber: Vec<String>,
    keep: Vec<String>,
    stack: Vec<String>,
    never_write: Vec<String>,
    entry: DspEntry,
}
/// The registers of the entry convention: the entry address (free to use: both adapters restore it) and the return address (keep).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DspEntry {
    entry: String,
    #[serde(rename = "return")]
    ret: String,
}
impl DspRegisters {
    /// (class, rule, entries) in table order.
    fn classes(&self) -> [(&'static str, &'static str, &Vec<String>); 4] {
        [
            ("clobber", "free to use", &self.clobber),
            (
                "keep",
                "save before the first write, restore before every return",
                &self.keep,
            ),
            (
                "stack",
                "the stack pointer: changes only by balanced pushes and pops (post-modify with M6 or M7, or MODIFY by a constant), holds its entry value at every return, is never loaded with another address",
                &self.stack,
            ),
            (
                "never_write",
                "no write at all: the stock interrupt code reads these at any instruction",
                &self.never_write,
            ),
        ]
    }
}
/// Group names of `[dsp.registers]`: the registers `dksharc::defuse::reg_name` prints for one name of the manual.
const REG_GROUPS: [(&str, &[&str]); 4] = [
    ("MR", &["MRF", "MRB", "MSF", "MSB"]),
    ("ASTAT", &["ASTATX", "ASTATY"]),
    ("STKY", &["STKYX", "STKYY"]),
    ("LCNTR", &["LCNTR", "CURLCNTR", "LADDR"]),
];
/// The page constants: `[page]` of `sdk/decl`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PageToml {
    /// `DK_PAGE_KNOBS`: the encoders on a page.
    knobs: usize,
    /// Glyphs, display kinds and routes that builders use: written to the public header.
    consts: Vec<MachineConst>,
}
/// The numbers of `dk_focus`: `[focus]` of `sdk/decl`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FocusToml {
    consts: Vec<FocusConst>,
    /// `dk_component_kind`.
    kinds: Vec<FocusConst>,
    /// `dk_focus_action`.
    actions: Vec<FocusConst>,
}

/// One number of `[focus]`. It may be below 0 (`DK_FOCUS_NONE`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FocusConst {
    name: String,
    value: i64,
    doc: String,
    /// A host build may define the name before the header, so it is a macro and no enumerator.
    #[serde(default)]
    host_override: bool,
}

/// The stock knob box: `[knob_box]` of `sdk/decl`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KnobBoxToml {
    /// Where the stock knob lights its pixels in a parameter cell (`DK_KNOB_BOX_*`, `DK_KNOB_PICTURE_W`).
    consts: Vec<MachineConst>,
}
/// A name a module may import: `[[import]]`, in the order of the runtime's table.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Import {
    name: String,
    /// Required unless `kind` is `helper`.
    sig: Option<String>,
    doc: String,
    /// What each parameter means, with its unit and range: `params = { name = "meaning, unit, range" }`. A key must be a parameter of `sig`. Only the
    /// public header's comment reads it (it is prose: no table, no ABI).
    #[serde(default)]
    params: BTreeMap<String, String>,
    /// What the result is, as the header's `@return`.
    returns: Option<String>,
    /// A C snippet for the header's `@code` block.
    example: Option<String>,
    /// The module whose presence the import needs (it is 0 without it).
    requires: Option<String>,
    /// `helper`: a compiler helper or a call declared in another header (no prototype in <dk/shared/imports.h>).
    kind: Option<String>,
    /// Where the runtime's function of this name is: its module below `package` of the runtime crate (`parameters::calls`), or `resident` for
    /// a row of the resident table. Every import the runtime's own table holds has one, and no other: `patchkit gen` writes the table from it.
    at: Option<String>,
    /// With `requires`: the runtime hands out a stub when that module is absent. The stub returns this value (`"0"`, `"-1"`), the status
    /// `DK_E_MISSING` (`"missing"`, for an `i32` result) or nothing (`"void"`).
    absent: Option<String>,
    /// The service the import belongs to (`[handle] services`). `service`, `since` and `context` are set together; only a compiler helper has none.
    service: Option<String>,
    /// The runtime version that added the import, "major.minor.patch" (at most `[runtime] version`). "next": added since the last release; it
    /// reads as `[runtime] version` until the release writes its number.
    since: Option<String>,
    /// Where the import may be called (`[handle] contexts`).
    context: Option<String>,
    /// A test-only import (of a test-only service): not in the runtime's table, the public headers or the docs.
    #[serde(default)]
    test: bool,
    /// The import is a function of a service file (an export of a `.dks`, listed in its header from the provided imports of its service): the runtime's table has no entry for it, and a module resolves it at load from the provider's
    /// exports (`dk_machine_page_set_turn_scale` of `machines.dks`).
    #[serde(default)]
    provided: bool,
    /// With `provided`: the module of the service's `dks/src` that holds the hand-written function (`fw`, `builder`, `glue`). Without it the export is a pure
    /// wrapper that `patchkit gen` writes to `gen_exports.rs`: `build::<name without dk_ and module_ctx_>(&ImportCore, args...)`.
    #[serde(default)]
    wrapper: Option<String>,
    /// With `provided`: an export that only the runtime calls by name (`handlers::exports`): it is in the file's export list and `gen_exports.rs`, and in no header, no
    /// document and no import table of a module.
    #[serde(default)]
    internal: bool,
}
/// The opaque handle types, services and call contexts of the service imports: `[handle]` of `sdk/decl`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Handle {
    /// C names (`dk_module_ctx`): `typedef struct <name> <name>;` in the generated imports header; a `u8` pointer in Rust.
    types: Vec<String>,
    services: Vec<String>,
    contexts: Vec<String>,
    /// The callback types of the service imports, by name (`io_step_fn`): the C type is `dk_<name>`, the Rust type `<Name>`. The names end in `_fn`.
    callbacks: BTreeMap<String, String>,
    /// The doc comment of each type and callback, by its name in `types` or `callbacks`.
    docs: BTreeMap<String, String>,
}
/// The typed C view of a contract: `[machine.c]`, `[fx.c]`. Entries are `"<type> <name> // doc"`; `fns` are `"<ret> <name>(<args>) // doc"`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CView {
    /// The input struct's fields; the names equal the contract's name list in order.
    #[serde(alias = "voice_in", alias = "fx_in")]
    pub input: Vec<String>,
    /// The descriptor struct's fields; the names equal the contract's name list in order.
    pub desc: Vec<String>,
    pub fns: Vec<String>,
    /// A block comment after the banner of the header.
    #[serde(default)]
    pub intro: Option<String>,
    /// A block comment before the entry points: register rules and calling convention.
    #[serde(default)]
    pub rules: Option<String>,
    /// A block comment above the descriptor struct (replaces the short default).
    #[serde(default)]
    pub desc_doc: Option<String>,
}
/// The SysEx protocol's numbers: `[protocol]` of `sdk/decl`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Protocol {
    version: u8,
    commands: BTreeMap<String, u8>,
    /// The commands of run-time service modules, by name (`REMOTE_KEY`): each lies in a range of `ranges`. A module registers them with `dk_host_register`.
    #[serde(default)]
    service: BTreeMap<String, u8>,
    status: BTreeMap<String, Status>,
    caps: BTreeMap<String, u32>,
    /// Command numbers a run-time module may register (`dk_host_register`): name -> [first, last]. Request numbers are 6 bits (bit 6 of the
    /// command byte marks a reply), so a range lies in 0x01..=0x3f and overlaps no command and no other range.
    #[serde(default)]
    ranges: BTreeMap<String, [u8; 2]>,
    limits: ProtoLimits,
    bulk: Bulk,
}
/// `[protocol.bulk]`: the framing and commands of the USB bulk link (docs/plans/usb-fast.md section 5).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bulk {
    magic: String,
    reply_flag: u8,
    header: u32,
    data_max: u32,
    align: u32,
    vid: u16,
    class: u8,
    packet: u32,
    nonce_len: u32,
    frame_slack: u32,
    flags: BTreeMap<String, u16>,
    commands: BTreeMap<String, u8>,
}
/// `[protocol.limits]`: the sizes of the upload protocol, generated into every language.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProtoLimits {
    max_chunk: u32,
    read_max: u32,
    peek_max: u32,
    max_request_wire: u32,
    max_reply_wire: u32,
    query_request_max: u32,
    query_reply_max: u32,
    pool_entry_bytes: u32,
    pool_page_max: u32,
}
impl ProtoLimits {
    /// (generated name, value) in file order.
    fn all(&self) -> [(&'static str, u32); 9] {
        [
            ("MAX_CHUNK", self.max_chunk),
            ("READ_MAX", self.read_max),
            ("PEEK_MAX", self.peek_max),
            ("MAX_REQUEST_WIRE", self.max_request_wire),
            ("MAX_REPLY_WIRE", self.max_reply_wire),
            ("QUERY_REQUEST_MAX", self.query_request_max),
            ("QUERY_REPLY_MAX", self.query_reply_max),
            ("POOL_ENTRY_BYTES", self.pool_entry_bytes),
            ("POOL_PAGE_MAX", self.pool_page_max),
        ]
    }
}
/// One `[[core_pool]]`: a pool of the core (`core.<name>`) that the CAPACITY reply reports from the runtime's own figures.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CorePoolDecl {
    name: String,
    /// Why the limit is what it is: `format`, `physical`, `budget` or `slots`.
    limit_kind: String,
    /// What one unit is.
    unit: String,
    /// At most 4 characters for the device menu; none: the menu shows no row.
    label: Option<String>,
    /// What a person reads in Workbench.
    title: String,
    #[allow(dead_code)]
    doc: String,
}
/// `[records]`: the record kinds of the `register` section and the resources of a module's `uses` (R7).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Records {
    /// The kinds the services declare (`[[service.record]]`): not a table of `sdk/decl`, filled by [`with_services`].
    #[serde(skip)]
    kinds: BTreeMap<String, RecKind>,
    resources: BTreeMap<String, Resource>,
}
/// One service: `[[service]]`, provided by a `.dks` provider (a module with `role = "service"`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ServiceDecl {
    name: String,
    /// A test-only service: not in public SDK headers, docs or templates.
    #[serde(default)]
    test: bool,
    /// The service file's version (`[module] version` of its manifest), packed like the runtime's: set by `with_services`, not in `sdk/decl`.
    #[serde(skip)]
    version: u32,
}
/// One record kind: its number, the whole record's length (header included) and the service that owns it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecKind {
    id: u32,
    len: u32,
    service: String,
    /// A module emits the record with `dk_record_add`.
    #[serde(default)]
    generic: bool,
    /// The DSP role of the kind (`dsp` of the `[[service.record]]`).
    #[serde(default)]
    dsp: Option<crate::service_record::DspRole>,
    /// What one record claims: units of a pool of the owning service, by pool name.
    #[serde(default)]
    claims: BTreeMap<String, u32>,
}
/// One resource of a module's `uses`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resource {
    id: u32,
    /// The pool of header table version 4 this resource is a claim on: the owning service (or `core`) and the pool's name.
    owner: String,
    pool: String,
}
/// `[settings]`: the settings record's area and its keys (docs/design/digikit-store.md, "The settings record").
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Copies of the record (the runtime writes the one that is not current): 2.
    pub copies: u32,
    /// Sectors of one copy.
    pub sectors: u32,
    pub key_max: u32,
    pub value_max: u32,
    /// The keys by owner: a key that starts with `prefix` is decoded as `value` by the host readers.
    pub key: Vec<SettingsKey>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsKey {
    pub prefix: String,
    pub value: String,
}

/// `[settings]` of the `sdk/decl` this crate was built with (the device files' `settings_sectors` must equal `copies * sectors`).
pub fn settings() -> Settings {
    sdk_embedded().settings
}

/// `[limits]` of `sdk/decl`: only the contract maxima, `[limits.max]`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LimitsSection {
    max: LimitsMax,
    format: FormatLimits,
    module_shortcuts: ShortcutLimits,
    /// `[limits.module_declaration]`: the layout of the declaration tables, by name (`dkrt_sdk::declaration`).
    module_declaration: BTreeMap<String, u32>,
    module_menu_row: MenuRowLimits,
}

/// `[limits.module_menu_row]`: the layout of a content module's or a service file's `dk_module_menu_row` (`dkrt_sdk::menu_row`, `<dk/shared/limits.h>`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MenuRowLimits {
    menu_row_def_bytes: u32,
    menu_row_def_open: u32,
    menu_row_def_arg: u32,
    menu_row_def_text: u32,
}
/// `[limits.module_shortcuts]`: the layout and limits of a content module's exported tables of actions and key bindings (`dkrt_sdk::shortcuts`, `<dk/shared/limits.h>`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShortcutLimits {
    action_def_bytes: u32,
    action_def_bytes_v1: u32,
    action_def_id: u32,
    action_def_label: u32,
    action_def_kind: u32,
    action_def_count: u32,
    action_def_reserved_b: u32,
    action_def_on: u32,
    action_def_off: u32,
    action_def_reserved_c: u32,
    action_def_arg: u32,
    action_def_scope: u32,
    binding_def_bytes: u32,
    binding_def_target: u32,
    binding_def_source: u32,
    binding_def_key_hold: u32,
    binding_def_key_press: u32,
    binding_def_number: u32,
    module_actions: u32,
    module_bindings: u32,
    action_label_bytes: u32,
    action_kind_trigger: u32,
    binding_source_key: u32,
    binding_source_cc: u32,
    binding_source_nrpn: u32,
    binding_source_note: u32,
}
/// `[format]`: the layout of the `.dkm` header and of its DSP section, as named `u32` constants.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormatLayout {
    consts: Vec<MachineConst>,
}
/// `[limits.format]`: the format limits of the `.dkm` loader that every host tool and the runtime share (`dkheader`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormatLimits {
    sel_v1_paths: u32,
    service_record_base: u32,
    dkm_header: u32,
    dsp_header: u32,
    max_relocs: u32,
    max_imports: u32,
    max_cf_imports: u32,
    max_state_voices: u32,
    max_state_bytes: u32,
    granule: u32,
    dsp_slack: u32,
    arena_hdr: u32,
    collect_bytes: u32,
    record_bytes: u32,
    record_ui_bytes: u32,
    record_align: u32,
    module_author_bytes: u32,
    module_display_name_bytes: u32,
    reserved_module_authors: Vec<String>,
    reserved_module_names: Vec<String>,
    reserved_module_advice: String,
    table_magic: u32,
    table_version: u32,
    provider_max: u32,
    boot_table_max: u32,
    install_sites: u32,
    relay_entry_bytes: u32,
    relay_sites: u32,
    relay_row_bytes: u32,
    relay_rows: u32,
    install_patches: u32,
    service_patches_max: u32,
    slots_max: u32,
    info_max: u32,
    module_type: Vec<IdentityName>,
    module_category: Vec<IdentityName>,
}
/// One value of an `IDENTITY` enum (`[[limits.format.module_type]]`, `[[limits.format.module_category]]`): the manifest string, the number in the entry, a doc.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityName {
    pub name: String,
    pub value: u8,
    /// What a person reads: the filter bar and the tall block of the menu.
    pub word: String,
    /// The short form of a compact row: 1 to `IDENTITY_TAG_MAX` printable characters.
    pub tag: String,
    pub doc: String,
}
/// The longest `tag`: a compact row's last column.
const IDENTITY_TAG_MAX: usize = 4;

/// Checks the words of both `IDENTITY` enums (printable, tags short, no value or name twice).
fn check_identity(sdk: &Sdk) -> Result<()> {
    let f = &sdk.limits.format;
    for (what, list) in [
        ("module_type", &f.module_type),
        ("module_category", &f.module_category),
    ] {
        for (i, v) in list.iter().enumerate() {
            let printable =
                |t: &str| !t.is_empty() && t.bytes().all(|c| (0x20..=0x7e).contains(&c));
            if !printable(&v.word) || !printable(&v.tag) || v.tag.len() > IDENTITY_TAG_MAX {
                return Err(err!(
                    "{SOURCE}: {what} {}: word and tag are printable text and the tag has at most {IDENTITY_TAG_MAX} characters",
                    v.name
                ));
            }
            if list[..i]
                .iter()
                .any(|o| o.name == v.name || o.value == v.value)
            {
                return Err(err!(
                    "{SOURCE}: {what} {} repeats a name or a value",
                    v.name
                ));
            }
        }
    }
    Ok(())
}
/// The constant name of an `IDENTITY` value: its manifest name in capitals, `-` as `_` (`lfo-shape` is `LFO_SHAPE`).
fn identity_const(n: &str) -> String {
    n.to_uppercase().replace('-', "_")
}
/// The Rust modules `module_type` and `category` of dkheader: a `u8` constant for each value and `NAMES`, the manifest strings with their values.
fn identity_mods(sdk: &Sdk) -> String {
    let mut s = String::new();
    for (m, doc, list) in [
        (
            "module_type",
            "The type of a module (`[module] type`): what it contributes. Declared in `[[limits.format.module_type]]` of sdk/decl.",
            &sdk.limits.format.module_type,
        ),
        (
            "category",
            "The display group of a module (`[module] category`). Declared in `[[limits.format.module_category]]` of sdk/decl.",
            &sdk.limits.format.module_category,
        ),
    ] {
        let _ = writeln!(s, "/// {doc}\npub mod {m} {{");
        for v in list {
            let _ = writeln!(s, "    /// {}.", v.doc);
            let _ = writeln!(
                s,
                "    pub const {}: u8 = {};",
                identity_const(&v.name),
                v.value
            );
        }
        let _ = writeln!(
            s,
            "    /// The manifest string and the value of every one, in file order."
        );
        let _ = writeln!(s, "    pub const NAMES: [(&str, u8); {}] = [", list.len());
        for v in list {
            let _ = writeln!(s, "        (\"{}\", {}),", v.name, identity_const(&v.name));
        }
        s.push_str("    ];\n");
        let _ = writeln!(
            s,
            "    /// Every value with its words, in the declared (display and sort) order: (manifest string, value, word, tag).\n    pub const ROWS: [(&str, u8, &str, &str); {}] = [",
            list.len()
        );
        for v in list {
            let _ = writeln!(
                s,
                "        (\"{}\", {}, \"{}\", \"{}\"),",
                v.name,
                identity_const(&v.name),
                v.word,
                v.tag
            );
        }
        s.push_str("    ];\n");
        s.push_str(
            "    /// The row of `value` in [`ROWS`], or none for a value that is not declared.\n    pub fn row(value: u8) -> Option<&'static (&'static str, u8, &'static str, &'static str)> {\n        ROWS.iter().find(|r| r.1 == value)\n    }\n",
        );
        s.push_str(
            "    /// The word of `value`.\n    pub fn word(value: u8) -> Option<&'static str> {\n        row(value).map(|r| r.2)\n    }\n",
        );
        s.push_str(
            "    /// The short tag of `value`.\n    pub fn tag(value: u8) -> Option<&'static str> {\n        row(value).map(|r| r.3)\n    }\n",
        );
        s.push_str("}\n");
    }
    s
}
/// The value of a `[format] consts` entry (the header offsets), 0 if it is missing.
fn header_const(sdk: &Sdk, name: &str) -> u32 {
    sdk.format
        .consts
        .iter()
        .find(|c| c.name == name)
        .map_or(0, |c| c.value)
}
/// The format limits in file order, then the ones that come from other keys: (generated name, value).
/// `MAX_VOICE_ROWS` (the voice entries, one for each run-time machine, of one DSP section) and `MAX_FX` are the contract maxima `machine_rows` and `fx_slots`.
/// A voice row is not a voice: the voices of one machine are `DK_MAX_VOICES` of `sdk/decl/machine.toml`.
fn format_limits(sdk: &Sdk) -> Vec<(&'static str, u32)> {
    let f = &sdk.limits.format;
    vec![
        ("DKM_HEADER", f.dkm_header),
        ("DSP_HEADER", f.dsp_header),
        ("MAX_RELOCS", f.max_relocs),
        ("MAX_IMPORTS", f.max_imports),
        ("MAX_CF_IMPORTS", f.max_cf_imports),
        ("MAX_STATE_VOICES", f.max_state_voices),
        ("MAX_STATE_BYTES", f.max_state_bytes),
        ("GRANULE", f.granule),
        ("DSP_SLACK", f.dsp_slack),
        ("ARENA_HDR", f.arena_hdr),
        ("COLLECT_BYTES", f.collect_bytes),
        ("RECORD_BYTES", f.record_bytes),
        ("RECORD_UI_BYTES", f.record_ui_bytes),
        ("RECORD_ALIGN", f.record_align),
        ("MODULE_AUTHOR_BYTES", f.module_author_bytes),
        ("MODULE_DISPLAY_NAME_BYTES", f.module_display_name_bytes),
        ("TABLE_MAGIC", f.table_magic),
        ("TABLE_VERSION", f.table_version),
        ("PROVIDER_MAX", f.provider_max),
        ("BOOT_TABLE_MAX", f.boot_table_max),
        ("INSTALL_SITES", f.install_sites),
        ("RELAY_ENTRY_BYTES", f.relay_entry_bytes),
        ("RELAY_SITES", f.relay_sites),
        ("RELAY_ROW_BYTES", f.relay_row_bytes),
        ("RELAY_ROWS", f.relay_rows),
        ("INSTALL_PATCHES", f.install_patches),
        ("SERVICE_PATCHES_MAX", f.service_patches_max),
        ("SLOTS_MAX", f.slots_max),
        ("INFO_MAX", f.info_max),
        ("DSP_SLOT_WORDS", sdk.dsp.slots.words),
        ("MAX_VOICE_ROWS", sdk.limits.max.machine_rows as u32),
        ("MAX_FX", sdk.limits.max.fx_slots as u32),
        ("SEL_V1_PATHS", f.sel_v1_paths),
        ("SERVICE_RECORD_BASE", f.service_record_base),
        // The paths a saved selection holds in all: the first `SEL_V1_PATHS` in the head record, the rest in a tail file.
        ("SEL_CEIL", sdk.limits.max.selection_paths as u32),
        ("BOOT_ROWS", sdk.limits.max.modules as u32),
        ("REC_CEIL", sdk.limits.max.modules as u32),
        ("MAX_MACHINE_TYPES", sdk.limits.max.machine_types as u32),
        ("MAX_MACHINE_PAGES", sdk.limits.max.machine_pages as u32),
        (
            "MAX_SHORTCUT_BINDINGS",
            sdk.limits.max.shortcut_bindings as u32,
        ),
        (
            "MAX_SHORTCUT_ACTIONS",
            sdk.limits.max.shortcut_actions as u32,
        ),
    ]
}

/// The shortcut limits in file order (`[limits.module_shortcuts]`): (generated name, value). The same numbers are `dkrt_sdk::shortcuts` and the `DK_` macros of `limits.h`.
fn shortcut_limits(sdk: &Sdk) -> Vec<(&'static str, u32)> {
    let s = &sdk.limits.module_shortcuts;
    vec![
        ("ACTION_DEF_BYTES", s.action_def_bytes),
        ("ACTION_DEF_BYTES_V1", s.action_def_bytes_v1),
        ("ACTION_DEF_ID", s.action_def_id),
        ("ACTION_DEF_LABEL", s.action_def_label),
        ("ACTION_DEF_KIND", s.action_def_kind),
        ("ACTION_DEF_COUNT", s.action_def_count),
        ("ACTION_DEF_RESERVED_B", s.action_def_reserved_b),
        ("ACTION_DEF_ON", s.action_def_on),
        ("ACTION_DEF_OFF", s.action_def_off),
        ("ACTION_DEF_RESERVED_C", s.action_def_reserved_c),
        ("ACTION_DEF_ARG", s.action_def_arg),
        ("ACTION_DEF_SCOPE", s.action_def_scope),
        ("BINDING_DEF_BYTES", s.binding_def_bytes),
        ("BINDING_DEF_TARGET", s.binding_def_target),
        ("BINDING_DEF_SOURCE", s.binding_def_source),
        ("BINDING_DEF_KEY_HOLD", s.binding_def_key_hold),
        ("BINDING_DEF_KEY_PRESS", s.binding_def_key_press),
        ("BINDING_DEF_NUMBER", s.binding_def_number),
        ("MODULE_ACTIONS", s.module_actions),
        ("MODULE_BINDINGS", s.module_bindings),
        ("ACTION_LABEL_BYTES", s.action_label_bytes),
        ("ACTION_KIND_TRIGGER", s.action_kind_trigger),
        ("BINDING_SOURCE_KEY", s.binding_source_key),
        ("BINDING_SOURCE_CC", s.binding_source_cc),
        ("BINDING_SOURCE_NRPN", s.binding_source_nrpn),
        ("BINDING_SOURCE_NOTE", s.binding_source_note),
    ]
}

/// The menu row's layout (`[limits.module_menu_row]`) in file order: (generated name, value).
fn menu_row_limits(sdk: &Sdk) -> Vec<(&'static str, u32)> {
    let m = &sdk.limits.module_menu_row;
    vec![
        ("MENU_ROW_DEF_BYTES", m.menu_row_def_bytes),
        ("MENU_ROW_DEF_OPEN", m.menu_row_def_open),
        ("MENU_ROW_DEF_ARG", m.menu_row_def_arg),
        ("MENU_ROW_DEF_TEXT", m.menu_row_def_text),
    ]
}

/// The record kinds and resources (`[records]`), one `KIND_`, `LEN_` and `RES_` constant each and the tables `KINDS` (kind, length,
/// owning service) and `RESOURCES` (id, name), with `indent`. The runtime (`gen_sdk.rs`) and dkheader (`gen_limits.rs`) carry the same text.
fn records_consts(sdk: &Sdk, indent: &str) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "{indent}/// The flag in the length word of a `KINDS_<SERVICE>` pair, of the service's `KINDS` item and of its declaration: the kind is generic, a record a module emits with `dk_record_add` (`generic = true` in its `[[service.record]]`). The runtime reads it from the service; it names no generic kind."
    );
    let _ = writeln!(s, "{indent}pub const KIND_GENERIC: u32 = 0x80000000;");
    let _ = writeln!(
        s,
        "{indent}/// The flag in the length word of a kind pair: the records of the kind carry the DSP voices of a module's DSP section, which bind to the keys of this kind (`dsp = \"voice\"`). The runtime reads it from the service; it names no service."
    );
    let _ = writeln!(s, "{indent}pub const KIND_DSP_VOICE: u32 = 0x40000000;");
    let _ = writeln!(
        s,
        "{indent}/// The flag in the length word of a kind pair: the DSP section has one effect record for each key of this kind (`dsp = \"fx\"`)."
    );
    let _ = writeln!(s, "{indent}pub const KIND_DSP_FX: u32 = 0x20000000;");
    let _ = writeln!(
        s,
        "{indent}/// Every flag of a kind's length word; the length is the rest."
    );
    let _ = writeln!(
        s,
        "{indent}pub const KIND_FLAGS: u32 = KIND_GENERIC | KIND_DSP_VOICE | KIND_DSP_FX;"
    );
    let mut kinds: Vec<_> = sdk.records.kinds.iter().collect();
    kinds.sort_by(|a, b| (&a.1.service, a.1.id).cmp(&(&b.1.service, b.1.id)));
    for (n, k) in &kinds {
        let _ = writeln!(
            s,
            "{indent}/// The kind `{}` of the service `{}`: a number local to the service.",
            n.to_lowercase(),
            k.service
        );
        let _ = writeln!(s, "{indent}pub const KIND_{n}: u32 = {};", k.id);
        let _ = writeln!(
            s,
            "{indent}/// The `name_hash` of the service that owns `KIND_{n}`: a record head and a `KEYS` group name it with the kind."
        );
        let _ = writeln!(
            s,
            "{indent}pub const SERVICE_{n}: u32 = 0x{:08x};",
            dkheader::name_hash(&k.service)
        );
        let _ = writeln!(s, "{indent}pub const LEN_{n}: u32 = {:#x};", k.len);
    }
    let _ = writeln!(
        s,
        "{indent}/// Every record kind, by service and number: (local kind, record length with its header, owning service)."
    );
    let _ = writeln!(
        s,
        "{indent}pub const KINDS: [(u32, u32, &str); {}] = [",
        kinds.len()
    );
    for (n, k) in &kinds {
        let _ = writeln!(s, "{indent}    (KIND_{n}, LEN_{n}, {:?}),", k.service);
    }
    let _ = writeln!(s, "{indent}];");
    let claiming: Vec<_> = kinds.iter().filter(|(_, k)| !k.claims.is_empty()).collect();
    let _ = writeln!(
        s,
        "{indent}/// What one record of a kind claims: (local kind, `name_hash` of the owning service, `name_hash` of the pool, units). The packer sums them over the records of a module."
    );
    let _ = writeln!(
        s,
        "{indent}pub const KIND_CLAIMS: [(u32, u32, u32, u32); {}] = [",
        claiming.iter().map(|(_, k)| k.claims.len()).sum::<usize>()
    );
    for (n, k) in &claiming {
        for (pool, units) in &k.claims {
            let _ = writeln!(
                s,
                "{indent}    (KIND_{n}, {:#010x}, {:#010x}, {units}),",
                dkheader::name_hash(&k.service),
                dkheader::name_hash(pool)
            );
        }
    }
    let _ = writeln!(s, "{indent}];");
    // a table for each service file that owns a kind (the `service!` glue of a `.dks` declares them)
    for d in sdk.service.iter() {
        let own: Vec<_> = kinds.iter().filter(|(_, k)| k.service == d.name).collect();
        if own.is_empty() {
            continue;
        }
        let _ = writeln!(
            s,
            "{indent}/// The kinds of the `{}` service: (kind, record length, with `KIND_GENERIC` set for a generic kind, `KIND_DSP_VOICE` or `KIND_DSP_FX` for the kind a DSP section binds to).",
            d.name
        );
        let _ = writeln!(
            s,
            "{indent}pub const KINDS_{}: [(u32, u32); {}] = [",
            d.name.to_uppercase().replace('-', "_"),
            own.len()
        );
        for (n, k) in &own {
            let mut len = format!("LEN_{n}");
            if k.generic {
                len.push_str(" | KIND_GENERIC");
            }
            match k.dsp {
                Some(crate::service_record::DspRole::Voice) => len.push_str(" | KIND_DSP_VOICE"),
                Some(crate::service_record::DspRole::Fx) => len.push_str(" | KIND_DSP_FX"),
                None => {}
            }
            let _ = writeln!(s, "{indent}    (KIND_{n}, {len}),");
        }
        let _ = writeln!(s, "{indent}];");
    }
    // a service of `[handle] services` that a `.dks` provides (no `rust` row) is not the runtime's: the planner must load its provider, so it is not in this list
    let runtime_services = runtime_service_names(sdk);
    let _ = writeln!(
        s,
        "{indent}/// The services of `[handle] services` that are in the runtime image (not the ones a `.dks` provides): the names a module's `NEEDS` meets without a provider (hashed by `dkheader::name_hash`)."
    );
    let _ = writeln!(
        s,
        "{indent}pub const HANDLE_SERVICES: [&str; {}] = [",
        runtime_services.len()
    );
    for n in &runtime_services {
        let _ = writeln!(s, "{indent}    {n:?},");
    }
    let _ = writeln!(s, "{indent}];");
    let _ = writeln!(
        s,
        "{indent}/// The kind names (the `name` of each `[[service.record]]`) with the owning service and the local number: the `kind` of a `[[record]]` of a module.toml."
    );
    let _ = writeln!(
        s,
        "{indent}pub const KIND_NAMES: [(&str, u32, u32); {}] = [",
        kinds.len()
    );
    for (n, _) in &kinds {
        let _ = writeln!(
            s,
            "{indent}    ({:?}, SERVICE_{n}, KIND_{n}),",
            n.to_lowercase()
        );
    }
    let _ = writeln!(s, "{indent}];");
    let dsp: Vec<_> = kinds.iter().filter(|(_, k)| k.dsp.is_some()).collect();
    let _ = writeln!(
        s,
        "{indent}/// The kinds a DSP section binds to: (owning service, local kind, `KIND_DSP_VOICE` or `KIND_DSP_FX`)."
    );
    let _ = writeln!(
        s,
        "{indent}pub const DSP_KINDS: [(u32, u32, u32); {}] = [",
        dsp.len()
    );
    for (n, k) in &dsp {
        let flag = match k.dsp {
            Some(crate::service_record::DspRole::Voice) => "KIND_DSP_VOICE",
            _ => "KIND_DSP_FX",
        };
        let _ = writeln!(s, "{indent}    (SERVICE_{n}, KIND_{n}, {flag}),");
    }
    let _ = writeln!(s, "{indent}];");
    let generic: Vec<_> = kinds.iter().filter(|(_, k)| k.generic).collect();
    let _ = writeln!(
        s,
        "{indent}/// The kinds a module emits with `dk_record_add`: (owning service, local kind)."
    );
    let _ = writeln!(
        s,
        "{indent}pub const GENERIC_KINDS: [(u32, u32); {}] = [",
        generic.len()
    );
    for (n, _) in &generic {
        let _ = writeln!(s, "{indent}    (SERVICE_{n}, KIND_{n}),");
    }
    let _ = writeln!(s, "{indent}];");
    let mut res: Vec<_> = sdk.records.resources.iter().collect();
    res.sort_by_key(|(_, r)| r.id);
    for (n, r) in &res {
        let _ = writeln!(s, "{indent}pub const RES_{n}: u32 = {};", r.id);
        let _ = writeln!(
            s,
            "{indent}/// The pool `{}.{}` that `{n}` claims in header table version 4: (`name_hash` of the owner, of the pool name).",
            r.owner, r.pool
        );
        let _ = writeln!(
            s,
            "{indent}pub const POOL_{n}: (u32, u32) = (0x{:08x}, 0x{:08x});",
            dkheader::name_hash(&r.owner),
            dkheader::name_hash(&r.pool)
        );
    }
    let _ = writeln!(
        s,
        "{indent}/// The resources of a module's `uses` in the order of their ids: (id, name)."
    );
    let _ = writeln!(
        s,
        "{indent}pub const RESOURCES: [(u32, &str); {}] = [",
        res.len()
    );
    for (n, _) in &res {
        let _ = writeln!(s, "{indent}    (RES_{n}, {:?}),", n.to_lowercase());
    }
    let _ = writeln!(s, "{indent}];");
    s
}

/// `runtime/core/src/rs/src/package/gen_services.rs`: the room of the row table, one cell for each file that can provide a service at once.
fn rust_services(_sdk: &Sdk) -> String {
    let mut s = format!("// {HEADER}\n\n");
    s.push_str("use dkrt_abi::provider::ProviderHandle;\n\n");
    s.push_str("/// The length of the row table: room for `PROVIDER_MAX` rows of loaded service files.\npub const ROWS_LEN: usize = dkrt_sdk::PROVIDER_MAX;\n\n");
    s.push_str("/// The row table: the loaded rows, in callback order (written by `provider_rows.rs` only; the empty tail is not part of any table).\npub static mut ROWS: [ProviderHandle; ROWS_LEN] = [ProviderHandle::EMPTY; ROWS_LEN];\n");
    s
}

/// `packages/dkheader/src/gen_limits.rs`: the format limits as `u32`. The `.dkm` header is `HEADER` here (`dkheader::HEADER`).
fn rust_limits(sdk: &Sdk) -> String {
    let mut s = format!("// {HEADER}\n\n");
    for (n, v) in format_limits(sdk) {
        let n = if n == "DKM_HEADER" { "HEADER" } else { n };
        let _ = writeln!(s, "pub const {n}: u32 = {v};");
    }
    for (n, words) in reserved_modules(sdk) {
        let words: Vec<String> = words.iter().map(|w| format!("{w:?}")).collect();
        let _ = writeln!(s, "pub const {n}: &[&str] = &[{}];", words.join(", "));
    }
    let _ = writeln!(
        s,
        "pub const RESERVED_MODULE_ADVICE: &str = {:?};",
        sdk.limits.format.reserved_module_advice
    );
    s.push('\n');
    for c in &sdk.format.consts {
        if let Some(d) = &c.doc {
            let _ = writeln!(s, "/// {d}");
        }
        let _ = writeln!(s, "pub const {}: u32 = {};", c.name, c.value);
    }
    s.push('\n');
    s.push_str(&records_consts(sdk, ""));
    s.push('\n');
    s.push_str(&identity_mods(sdk));
    s.push('\n');
    s.push_str(&contract_mod(
        "fx",
        "DK_FX",
        &sdk.fx.consts,
        &sdk.fx.fx_in,
        &sdk.fx.desc,
    ));
    s.push('\n');
    s.push_str(&contract_mod(
        "machine",
        "DK",
        &sdk.machine.consts,
        &sdk.machine.voice_in,
        &sdk.machine.desc,
    ));
    s.push('\n');
    s.push_str("/// The effect routes of `[page] consts` (`DK_ROUTE_*`), the ones a `.dkm` records.\npub mod page {\n");
    for c in sdk
        .page
        .consts
        .iter()
        .filter(|c| c.name.starts_with("DK_ROUTE_"))
    {
        let _ = writeln!(s, "    pub const {}: u32 = {};", c.name, c.value);
    }
    s.push_str("}\n");
    s
}

/// One module of the contract's numbers for Rust: the constants of `[fx]` or `[machine]`, then the byte and word offsets of the input
/// and desc fields (the names and values of the C header, `DK_FX_DESC_N_PARAMS`, `DK_FX_DESC_W_N_PARAMS`, ...).
fn contract_mod(
    name: &str,
    prefix: &str,
    consts: &[MachineConst],
    input: &[String],
    desc: &[String],
) -> String {
    let mut s = format!(
        "/// The `[{name}]` contract of sdk/sdk.toml (the numbers of <dk/{}/gen/{name}_consts.h>).\npub mod {name} {{\n",
        surface::of_contract(name)
    );
    for c in consts {
        let _ = writeln!(s, "    pub const {}: u32 = {};", c.name, c.value);
    }
    for (kind, fields) in [("IN", input), ("DESC", desc)] {
        for (i, f) in fields.iter().enumerate() {
            let _ = writeln!(
                s,
                "    pub const {prefix}_{kind}_{}: u32 = {};",
                f.to_uppercase(),
                i * 4
            );
        }
        let _ = writeln!(
            s,
            "    pub const {prefix}_{kind}_BYTES: u32 = {};",
            fields.len() * 4
        );
        for (i, f) in fields.iter().enumerate() {
            let _ = writeln!(
                s,
                "    pub const {prefix}_{kind}_W_{}: u32 = {i};",
                f.to_uppercase()
            );
        }
        let _ = writeln!(
            s,
            "    pub const {prefix}_{kind}_WORDS: u32 = {};",
            fields.len()
        );
    }
    s.push_str("}\n");
    s
}
/// The contract maxima of the capacity limits: `[limits.max]` of `sdk/decl`. A device's `[limits]` value (and its `[digikit]`
/// `dsp_area_bytes`) may not exceed them; `patchkit gen` refuses it (`devgen`).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitsMax {
    pub modules: u64,
    pub selection_paths: u64,
    pub map_entries: u64,
    pub fx_slots: u64,
    pub send_slots: u64,
    pub dsp_area_bytes: u64,
    pub param_rows: u64,
    pub page_rows: u64,
    pub machine_rows: u64,
    pub stage_bytes: u64,
    pub machine_types: u64,
    pub machine_pages: u64,
    pub shortcut_bindings: u64,
    pub shortcut_actions: u64,
    pub lfo_waves: u64,
}

/// The value of the `[limits.max]` key `key`.
pub fn limits_max_value(m: &LimitsMax, key: &str) -> Option<u64> {
    Some(match key {
        "modules" => m.modules,
        "selection_paths" => m.selection_paths,
        "map_entries" => m.map_entries,
        "fx_slots" => m.fx_slots,
        "send_slots" => m.send_slots,
        "dsp_area_bytes" => m.dsp_area_bytes,
        "param_rows" => m.param_rows,
        "page_rows" => m.page_rows,
        "machine_rows" => m.machine_rows,
        "stage_bytes" => m.stage_bytes,
        "machine_types" => m.machine_types,
        "machine_pages" => m.machine_pages,
        "shortcut_bindings" => m.shortcut_bindings,
        "shortcut_actions" => m.shortcut_actions,
        "lfo_waves" => m.lfo_waves,
        _ => return None,
    })
}

/// `DK_PAGE_KNOBS` (`[page] knobs` in `sdk/decl`): the encoders on a page.
fn page_knobs_of(sdk: &Sdk) -> usize {
    sdk.page.knobs
}

/// `DK_PAGE_KNOBS` of the `sdk/decl` this crate was built with.
pub fn page_knobs() -> usize {
    page_knobs_of(&sdk_embedded())
}

/// `[input]`: the numbers of the input events a module gets (kinds, flag bits, the level encoder, the view pool).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputToml {
    consts: Vec<MachineConst>,
}

/// `[keys]`: the logical key names in the order of their numbers.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeysToml {
    order: Vec<String>,
    groups: Vec<String>,
}

/// The logical key names of `[keys] order` of the `sdk/decl` this crate was built with: the first is `DK_KEY_` number 1.
pub fn key_order() -> Vec<String> {
    sdk_embedded().keys.order
}

pub use dkrt_sdk::binding_keys::KEY_GROUP_BASE;

/// The key group names in the order of their numbers: group `i` is `KEY_GROUP_BASE + i + 1`.
pub fn key_group_order() -> Vec<String> {
    sdk_embedded().keys.groups
}

/// The contract maxima of the `sdk/decl` this crate was built with.
pub fn limits_max() -> LimitsMax {
    sdk_embedded().limits.max
}

/// The slots of the hook stubs, in index order: the names of `[dsp.slots]` of the `sdk/decl` this crate was built with.
pub fn dsp_slot_names() -> Vec<String> {
    sdk_embedded().dsp.slots.all().cloned().collect()
}

/// The words of the slot block of core/dsp-link (`[dsp.slots] words` of the `sdk/decl` this crate was built with).
pub fn dsp_slot_words() -> u32 {
    sdk_embedded().dsp.slots.words
}

/// `[limits.max]` of a `sdk/decl` text (for the tests).
pub fn limits_max_of(text: &str) -> Result<LimitsMax> {
    Ok(parse(text)?.limits.max)
}

/// `[load]`: the load-result codes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Load {
    status: BTreeMap<String, Status>,
    /// The state of a module of the boot selection (`[load.state]`).
    #[serde(default)]
    state: BTreeMap<String, State>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    code: u8,
    text: String,
}
/// The sample pool numbers: `[sample]` of `sdk/decl`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleToml {
    /// Bins of `sample_pool_peaks`.
    peak_bins: u32,
    /// Most columns of `sample_pool_peaks_window`.
    window_max: u32,
    /// Entries of one pool.
    pool_entries: u32,
    /// The 32-bit words of `dk_sample_pool_entry`, in order.
    pool_entry: Vec<String>,
    /// The words of one control set, in order.
    pool_ctl: Vec<String>,
    /// The words reserved for one control set (at least `pool_ctl`).
    pool_ctl_words: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Status {
    code: i32,
    text: String,
}
/// The machine contract's numbers: `[machine]` of `sdk/decl`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Machine {
    pub consts: Vec<MachineConst>,
    /// Field names of `struct dk_voice_in` in order (each field is 4 bytes).
    pub voice_in: Vec<String>,
    /// Field names of `struct dk_machine_desc` in order (each field is 4 bytes).
    pub desc: Vec<String>,
    /// The typed view that `sdk/include/dk/machines/gen/machine.h` is written from.
    pub c: CView,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineConst {
    pub name: String,
    pub value: u32,
    /// Printed as a comment above the constant in the consts header.
    #[serde(default)]
    pub doc: Option<String>,
}

/// The FX contract's numbers: `[fx]` of `sdk/decl`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fx {
    pub consts: Vec<MachineConst>,
    /// Field names of `struct dk_fx_in` in order (each field is 4 bytes).
    pub fx_in: Vec<String>,
    /// Field names of `struct dk_fx_desc` in order (each field is 4 bytes).
    pub desc: Vec<String>,
    /// The typed view that `sdk/include/dk/fx/gen/fx.h` is written from.
    pub c: CView,
}

/// `[fx]` of a `sdk/decl` text (for the header test).
pub fn fx(text: &str) -> Result<Fx> {
    Ok(parse(text)?.fx)
}

/// `[machine]` of a `sdk/decl` text (for the header test).
pub fn machine(text: &str) -> Result<Machine> {
    Ok(parse(text)?.machine)
}
/// `[declaration_tables]`: the first versions that take a content module's declaration tables.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclarationTables {
    runtime: String,
    machines: String,
    fx: String,
}

/// `[declaration_features]`: for each newer field or flag of the declaration tables, the first versions that take it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclarationFeatureFloors {
    setting_words: FeatureFloorToml,
    offered: FeatureFloorToml,
    retired: FeatureFloorToml,
    depends: FeatureFloorToml,
    keeps_level: FeatureFloorToml,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeatureFloorToml {
    runtime: String,
    /// Only a feature that the machines service acts on.
    machines: Option<String>,
}

impl DeclarationFeatureFloors {
    fn of(&self, feature: DeclarationFeature) -> &FeatureFloorToml {
        match feature {
            DeclarationFeature::SettingWord => &self.setting_words,
            DeclarationFeature::Offered => &self.offered,
            DeclarationFeature::Retired => &self.retired,
            DeclarationFeature::Depends => &self.depends,
            DeclarationFeature::KeepsLevel => &self.keeps_level,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Runtime {
    version: String,
    /// The runtime version that introduced local service registration.
    service_registration: String,
    /// The runtime version that first handles resident query exports separately.
    resident_query: String,
    /// The runtime version that first accepts a version 2 Workbench settings descriptor.
    workbench_typed: String,
    /// The runtime version that first accepts Workbench query tables and the MODULE_UI call verb.
    workbench_queries: String,
    /// The runtime version that first knows the processor part (`PART_PROCESSOR`) of a provider row.
    processor_part: String,
    /// The runtime version that first knows the command part (`PART_COMMAND`) of a provider row.
    command_part: String,
    /// The runtime version that first reads a `dk_module_menu_row`.
    module_menu_row: String,
    /// The runtime version that first knows the parameter store part (`PART_PARAMETERS`) of a provider row.
    parameters_part: String,
    /// The runtime version that first knows the knob store part (`PART_DEVICE_KNOBS`) of a provider row.
    device_knobs_part: String,
    /// The runtime version that first accepts a content module with exports or the identity entry.
    module_exports: String,
    /// The runtime version that first reads the `count` of a numbered action.
    action_numbers: String,
    /// The runtime version that first reads a content module's `dk_module_bindings`.
    module_bindings: String,
    /// The runtime version that first has the 2 MiB module arena: the floor of a file that does not fit the 512 KiB one.
    large_arena: String,
}
/// The runtime version of a parsed file as (major, minor, patch).
fn runtime_parts(sdk: &Sdk) -> Result<(u8, u8, u8)> {
    let s = &sdk.runtime.version;
    let p: Vec<&str> = s.split('.').collect();
    if p.len() != 3 {
        return Err(err!(
            "{SOURCE}: runtime version {s:?}: expected major.minor.patch"
        ));
    }
    let mut v = [0u8; 3];
    for (i, x) in p.iter().enumerate() {
        v[i] = x.parse().map_err(|_| {
            err!("{SOURCE}: runtime version {s:?}: each part is a number from 0 to 255")
        })?;
    }
    Ok((v[0], v[1], v[2]))
}

/// "major.minor.patch" (each part 0 to 255) packed major << 16 | minor << 8 | patch.
fn parse_runtime(s: &str) -> std::result::Result<u32, String> {
    let p: Vec<&str> = s.split('.').collect();
    if p.len() != 3 {
        return Err("expected major.minor.patch".into());
    }
    let mut v = 0u32;
    for x in p {
        let n: u8 = x
            .parse()
            .map_err(|_| "each part is a number from 0 to 255".to_string())?;
        v = v << 8 | u32::from(n);
    }
    Ok(v)
}

fn pack_runtime((a, b, c): (u8, u8, u8)) -> u32 {
    u32::from(a) << 16 | u32::from(b) << 8 | u32::from(c)
}

/// The runtime version of the `sdk/decl` this crate was built with, packed major << 16 | minor << 8 | patch.
/// The first version of the runtime's current MINOR (`version` with PATCH 0), packed: the least word 0x30 of a module that links a runtime import or uses a runtime fact.
/// The loader takes only its own MAJOR and MINOR there, since a MINOR may change or remove a runtime import.
pub fn minor_runtime() -> u32 {
    let sdk = sdk_embedded();
    parse_runtime(&sdk.runtime.version).expect("sdk/decl [runtime] version") & !255
}

/// Minimum runtime for packages using service registration metadata.
pub fn service_registration_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.service_registration)
        .expect("sdk/decl [runtime] service_registration")
}

/// Minimum runtime for a provider with a resident query export.
pub fn resident_query_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.resident_query)
        .expect("sdk/decl [runtime] resident_query")
}

/// Minimum runtime for a module whose Workbench settings descriptor is version 2.
pub fn workbench_typed_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.workbench_typed)
        .expect("sdk/decl [runtime] workbench_typed")
}

/// The first versions that take one declaration feature, packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeatureFloor {
    pub runtime: u32,
    /// 0: the machines service has no part in it.
    pub machines: u32,
}

pub fn declaration_feature_floor(feature: DeclarationFeature) -> FeatureFloor {
    let sdk = sdk_embedded();
    let floor = sdk.declaration_features.of(feature);
    let version = |s: &str| parse_runtime(s).expect("sdk/decl [declaration_features] version");
    FeatureFloor {
        runtime: version(&floor.runtime),
        machines: floor.machines.as_deref().map_or(0, version),
    }
}

/// Minimum runtime for a content module with a numbered action.
pub fn action_numbers_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.action_numbers)
        .expect("sdk/decl [runtime] action_numbers")
}

/// Minimum runtime for a file that declares a DIGIKIT menu row.
pub fn module_menu_row_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.module_menu_row)
        .expect("sdk/decl [runtime] module_menu_row")
}

/// Minimum runtime for a module that declares Workbench queries.
pub fn processor_part_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.processor_part)
        .expect("sdk/decl [runtime] processor_part")
}

/// Minimum runtime for a service file that carries the command part.
pub fn command_part_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.command_part).expect("sdk/decl [runtime] command_part")
}

/// The floor of a file that carries the device knob store part.
pub fn device_knobs_part_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.device_knobs_part)
        .expect("sdk/decl [runtime] device_knobs_part")
}

/// The floor of a file that carries the parameter store part.
pub fn parameters_part_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.parameters_part)
        .expect("sdk/decl [runtime] parameters_part")
}

/// Minimum runtime for a content module that has exports or the identity entry.
pub fn module_exports_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.module_exports)
        .expect("sdk/decl [runtime] module_exports")
}

/// Minimum runtime for a content module that has declaration tables: the one that reads them.
pub fn declaration_tables_runtime() -> u32 {
    parse_runtime(&sdk_embedded().declaration_tables.runtime)
        .expect("sdk/decl [declaration_tables] runtime")
}

/// The first version of each service that takes declaration tables, packed: `(machines, fx)`.
pub fn declaration_tables_services() -> (u32, u32) {
    let tables = sdk_embedded().declaration_tables;
    let version =
        |s: &str| parse_runtime(s).expect("sdk/decl [declaration_tables] service version");
    (version(&tables.machines), version(&tables.fx))
}

/// The service floors of `[declaration_tables]` and `[declaration_features]` against the service's own version: one that a provider of that version cannot meet would
/// refuse a module.
fn declaration_floor_met(sdk: &Sdk, service: &str, version: u32) -> Result<()> {
    let floors: Vec<&String> = match service {
        "machines" => std::iter::once(&sdk.declaration_tables.machines)
            .chain(
                DeclarationFeature::ALL
                    .into_iter()
                    .filter_map(|f| sdk.declaration_features.of(f).machines.as_ref()),
            )
            .collect(),
        "fx" => vec![&sdk.declaration_tables.fx],
        _ => return Ok(()),
    };
    for floor in floors {
        let floor = parse_runtime(floor)?;
        if floor >> 8 != version >> 8 || floor > version {
            return Err(err!(
                "{SOURCE}: a declaration floor of {service} has another MAJOR.MINOR than the service's version, or is above it"
            ));
        }
    }
    Ok(())
}

/// Minimum runtime for a content module that has default bindings.
pub fn module_bindings_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.module_bindings)
        .expect("sdk/decl [runtime] module_bindings")
}

/// Minimum runtime for a file that does not fit the module arena of an older runtime.
pub fn large_arena_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.large_arena).expect("sdk/decl [runtime] large_arena")
}

pub fn workbench_queries_runtime() -> u32 {
    parse_runtime(&sdk_embedded().runtime.workbench_queries)
        .expect("sdk/decl [runtime] workbench_queries")
}

pub fn embedded_runtime() -> u32 {
    let sdk = sdk_embedded();
    pack_runtime(runtime_parts(&sdk).expect("sdk/decl runtime version"))
}

/// `[spans]`: the non-module owners of the runtime's profiling spans.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spans {
    phases: Vec<String>,
    polls: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    f_error: u16,
    f_keep: u16,
    level_shift: u16,
    level_mask: u16,
    source_shift: u16,
    source_mask: u16,
    #[serde(default)]
    consts: BTreeMap<String, u32>,
    #[serde(default)]
    guard_kinds: BTreeMap<String, String>,
    kind: Vec<Kind>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Kind {
    id: u16,
    name: String,
    args: Vec<String>,
}

/// `sdk` with the record kinds the services declare in their manifests (`[[service.record]]`): one kind per record, named by the record name in upper case. A kind number is
/// local to its service (each service numbers its kinds from 1; a record names its kind by the service hash and the number), the names are unique across the services,
/// and each owner is a `[[service]]` row.
fn with_services(mut sdk: Sdk, services: &[crate::service_catalogue::ServiceFile]) -> Result<Sdk> {
    for f in services {
        if let Some(d) = sdk.service.iter_mut().find(|d| d.name == f.service) {
            d.version =
                parse_runtime(&f.version).map_err(|e| err!("{}: [module] version: {e}", f.path))?;
        }
        if let Some(version) = sdk.service.iter().find(|d| d.name == f.service) {
            declaration_floor_met(&sdk, &f.service, version.version)?;
        }
        let mut seen: Vec<u32> = vec![];
        for r in &f.decl.record {
            let name = r.name.to_uppercase();
            let k = RecKind {
                id: u32::from(r.kind),
                len: r.len,
                service: f.service.clone(),
                generic: r.generic,
                dsp: r.dsp,
                claims: r.claims.clone(),
            };
            if !sdk.service.iter().any(|d| d.name == f.service) {
                return Err(err!(
                    "{}: record kind {name}: the service {} is not a [[service]] of {SOURCE}",
                    f.path,
                    f.service
                ));
            }
            if k.id == 0 || seen.contains(&k.id) {
                return Err(err!(
                    "{}: record kind {name} (number {}): the kinds of a service are numbered from 1 and each number is used once",
                    f.path,
                    k.id
                ));
            }
            if sdk.records.kinds.contains_key(&name) {
                return Err(err!(
                    "{}: record kind {name} is used by another service: the names of the kinds are unique across services",
                    f.path
                ));
            }
            seen.push(k.id);
            sdk.records.kinds.insert(name, k);
        }
    }
    Ok(sdk)
}

/// `since = "next"` as the version of the tree: the one place that knows the word. A service's import is on the service's scale, which a
/// release of that service moves, so it takes no "next".
fn resolve_next(sdk: &mut Sdk) -> Result<()> {
    for im in &mut sdk.import {
        if im.since.as_deref() != Some("next") {
            continue;
        }
        if im.provided {
            return Err(err!(
                "{SOURCE}: [[import]] {}: since \"next\" is for an import the runtime serves; a provided one has its service's version",
                im.name
            ));
        }
        im.since = Some(sdk.runtime.version.clone());
    }
    Ok(())
}

fn parse(text: &str) -> Result<Sdk> {
    let mut sdk: Sdk = toml::from_str(text).map_err(|e| err!("{SOURCE}: {e}"))?;
    resolve_next(&mut sdk)?;
    let mut last = 0;
    for k in &sdk.log.kind {
        if k.id <= last {
            return Err(err!(
                "{SOURCE}: kind {} ({}) is not in ascending order",
                k.id,
                k.name
            ));
        }
        last = k.id;
        if k.args.len() != 5 {
            return Err(err!("{SOURCE}: kind {} ({}) needs 5 args", k.id, k.name));
        }
    }
    for (i, k) in sdk.log.kind.iter().enumerate() {
        if sdk.log.kind[..i].iter().any(|o| o.name == k.name) {
            return Err(err!("{SOURCE}: kind name {} twice", k.name));
        }
    }
    runtime_parts(&sdk)?;
    guards(&sdk)?;
    sample_checked(&sdk)?;
    registers_checked(&sdk)?;
    let p = &sdk.protocol;
    for (i, (n, v)) in p.commands.iter().enumerate() {
        if p.commands.iter().skip(i + 1).any(|(_, w)| w == v) {
            return Err(err!(
                "{SOURCE}: protocol command number {v:#04x} ({n}) twice"
            ));
        }
    }
    for (i, (n, [first, last])) in p.ranges.iter().enumerate() {
        if *first == 0 || first > last || *last > 0x3f {
            return Err(err!(
                "{SOURCE}: protocol range {n}: [{first:#04x}, {last:#04x}] is not inside 0x01..=0x3f"
            ));
        }
        let hit = |v: u8| v >= *first && v <= *last;
        if let Some((c, _)) = p.commands.iter().find(|(_, v)| hit(**v)) {
            return Err(err!("{SOURCE}: protocol range {n} holds the command {c}"));
        }
        if let Some((o, _)) = p
            .ranges
            .iter()
            .skip(i + 1)
            .find(|(_, [f, l])| f <= last && first <= l)
        {
            return Err(err!("{SOURCE}: protocol ranges {n} and {o} overlap"));
        }
    }
    for (i, (n, v)) in p.service.iter().enumerate() {
        if !p.ranges.values().any(|[f, l]| v >= f && v <= l) {
            return Err(err!(
                "{SOURCE}: protocol service command {n} ({v:#04x}) is in no range of [protocol.ranges]"
            ));
        }
        if p.service.iter().skip(i + 1).any(|(_, w)| w == v) {
            return Err(err!(
                "{SOURCE}: protocol service command number {v:#04x} ({n}) twice"
            ));
        }
    }
    for (i, (n, v)) in p.caps.iter().enumerate() {
        if *v > 31 {
            return Err(err!("{SOURCE}: protocol cap {n}: bit {v} is not below 32"));
        }
        if p.caps.iter().skip(i + 1).any(|(_, w)| w == v) {
            return Err(err!("{SOURCE}: protocol cap bit {v} ({n}) twice"));
        }
    }
    for (i, c) in sdk.core_pool.iter().enumerate() {
        let n = &c.name;
        if !matches!(
            c.limit_kind.as_str(),
            "format" | "physical" | "budget" | "slots" | "internal"
        ) {
            return Err(err!(
                "{SOURCE}: core pool {n}: `limit_kind` is format, physical, budget, slots or internal"
            ));
        }
        if c.label.as_deref().is_some_and(|l| {
            l.is_empty() || l.len() > 4 || !l.bytes().all(|b| (0x20..=0x7e).contains(&b))
        }) {
            return Err(err!(
                "{SOURCE}: core pool {n}: a label is 1 to 4 printable ASCII characters"
            ));
        }
        if sdk.core_pool.iter().skip(i + 1).any(|w| w.name == c.name) {
            return Err(err!("{SOURCE}: core pool {n} twice"));
        }
    }
    let registration = parse_runtime(&sdk.runtime.service_registration)?;
    let version = parse_runtime(&sdk.runtime.version)?;
    if registration > version {
        return Err(err!(
            "{SOURCE}: [runtime] service_registration is newer than version"
        ));
    }
    let query = parse_runtime(&sdk.runtime.resident_query)?;
    if query < registration || query > version {
        return Err(err!(
            "{SOURCE}: [runtime] resident_query must be between service_registration and version"
        ));
    }
    let typed = parse_runtime(&sdk.runtime.workbench_typed)?;
    if typed < query || typed > version {
        return Err(err!(
            "{SOURCE}: [runtime] workbench_typed must be between resident_query and version"
        ));
    }
    let queries = parse_runtime(&sdk.runtime.workbench_queries)?;
    if queries < typed || queries > version {
        return Err(err!(
            "{SOURCE}: [runtime] workbench_queries must be between workbench_typed and version"
        ));
    }
    let processor = parse_runtime(&sdk.runtime.processor_part)?;
    if processor < queries || processor > version {
        return Err(err!(
            "{SOURCE}: [runtime] processor_part must be between workbench_queries and version"
        ));
    }
    let command = parse_runtime(&sdk.runtime.command_part)?;
    if command < queries || command > version {
        return Err(err!(
            "{SOURCE}: [runtime] command_part must be between workbench_queries and version"
        ));
    }
    let parameters = parse_runtime(&sdk.runtime.parameters_part)?;
    if parameters < queries || parameters > version {
        return Err(err!(
            "{SOURCE}: [runtime] parameters_part must be between workbench_queries and version"
        ));
    }
    let knobs = parse_runtime(&sdk.runtime.device_knobs_part)?;
    if knobs < queries || knobs > version {
        return Err(err!(
            "{SOURCE}: [runtime] device_knobs_part must be between workbench_queries and version"
        ));
    }
    let exports = parse_runtime(&sdk.runtime.module_exports)?;
    if exports < queries || exports > version {
        return Err(err!(
            "{SOURCE}: [runtime] module_exports must be between workbench_queries and version"
        ));
    }
    let bindings = parse_runtime(&sdk.runtime.module_bindings)?;
    if bindings < exports || bindings > version {
        return Err(err!(
            "{SOURCE}: [runtime] module_bindings must be between module_exports and version"
        ));
    }
    let numbers = parse_runtime(&sdk.runtime.action_numbers)?;
    if numbers < exports || numbers > version {
        return Err(err!(
            "{SOURCE}: [runtime] action_numbers must be between module_exports and version"
        ));
    }
    let large = parse_runtime(&sdk.runtime.large_arena)?;
    if large < bindings || large > version {
        return Err(err!(
            "{SOURCE}: [runtime] large_arena must be between module_bindings and version"
        ));
    }
    let menu_row = parse_runtime(&sdk.runtime.module_menu_row)?;
    if menu_row < exports || menu_row > version {
        return Err(err!(
            "{SOURCE}: [runtime] module_menu_row must be between module_exports and version"
        ));
    }
    let tables = parse_runtime(&sdk.declaration_tables.runtime)?;
    if tables > version {
        return Err(err!(
            "{SOURCE}: [declaration_tables] runtime must not be above [runtime] version"
        ));
    }
    // the loader takes only its own MAJOR and MINOR in word 0x30, so a floor on an older MINOR could never be met: it moves to the new MINOR with `version`
    for (name, floor) in [
        ("processor_part", processor),
        ("command_part", command),
        ("parameters_part", parameters),
        ("device_knobs_part", knobs),
        ("module_exports", exports),
        ("module_bindings", bindings),
        ("action_numbers", numbers),
        ("large_arena", large),
        ("module_menu_row", menu_row),
        ("[declaration_tables] runtime", tables),
    ] {
        if floor >> 8 != version >> 8 {
            return Err(err!(
                "{SOURCE}: [runtime] {name} has another MAJOR.MINOR than version: a file with this feature needs the runtime's own MINOR, so raise it with `version` at every MINOR"
            ));
        }
    }
    for feature in DeclarationFeature::ALL {
        let floor = parse_runtime(&sdk.declaration_features.of(feature).runtime)?;
        if floor > version || floor >> 8 != version >> 8 {
            return Err(err!(
                "{SOURCE}: [declaration_features] {feature:?} has another MAJOR.MINOR than version, or is above it"
            ));
        }
    }
    for (i, (n, r)) in sdk.records.resources.iter().enumerate() {
        if r.id == 0
            || sdk
                .records
                .resources
                .iter()
                .skip(i + 1)
                .any(|(_, w)| w.id == r.id)
        {
            return Err(err!("{SOURCE}: resource {n}: the number is 0 or twice"));
        }
    }
    let st = &sdk.settings;
    if st.copies != 2 || st.sectors == 0 || st.key_max == 0 || st.key_max > 255 || st.value_max == 0
    {
        return Err(err!(
            "{SOURCE}: [settings] needs 2 copies, a size, a key limit of 1 to 255 and a value limit"
        ));
    }
    // a record holds its header (18 bytes), one entry of the longest key and the longest value must fit in a copy
    if u64::from(st.sectors) * 512 < 18 + 3 + u64::from(st.key_max) + u64::from(st.value_max) {
        return Err(err!(
            "{SOURCE}: [settings] a copy is too small for one entry of the longest key and value"
        ));
    }
    for (i, k) in st.key.iter().enumerate() {
        if !["u8", "route", "u8x16"].contains(&k.value.as_str()) {
            return Err(err!(
                "{SOURCE}: [[settings.key]] {}: unknown value kind {}",
                k.prefix,
                k.value
            ));
        }
        if k.prefix.is_empty()
            || !k.prefix.ends_with('/')
            || st.key[..i].iter().any(|o| o.prefix == k.prefix)
        {
            return Err(err!(
                "{SOURCE}: [[settings.key]] prefix {:?} is empty, does not end in / or is twice",
                k.prefix
            ));
        }
    }
    for (i, (n, s)) in sdk.load.state.iter().enumerate() {
        if sdk
            .load
            .state
            .iter()
            .skip(i + 1)
            .any(|(_, t)| t.code == s.code)
        {
            return Err(err!("{SOURCE}: load state code {} ({n}) twice", s.code));
        }
    }
    for (what, table) in [("protocol", &p.status), ("load", &sdk.load.status)] {
        for (i, (n, s)) in table.iter().enumerate() {
            if s.code >= 0 || (what == "protocol" && s.code < -128) {
                return Err(err!(
                    "{SOURCE}: {what} status {n}: code {} out of range",
                    s.code
                ));
            }
            if table.iter().skip(i + 1).any(|(_, t)| t.code == s.code) {
                return Err(err!("{SOURCE}: {what} status code {} ({n}) twice", s.code));
            }
        }
    }
    check_views(&sdk)?;
    Ok(sdk)
}

/// The statuses in the order of their codes, from -1 down.
fn by_code(t: &BTreeMap<String, Status>) -> Vec<(&String, &Status)> {
    let mut v: Vec<_> = t.iter().collect();
    v.sort_by_key(|(_, s)| -s.code);
    v
}

/// The (name, value) pairs of a table in value order.
fn by_value<T: Ord + Copy>(t: &BTreeMap<String, T>) -> Vec<(&String, T)> {
    let mut v: Vec<_> = t.iter().map(|(n, x)| (n, *x)).collect();
    v.sort_by_key(|(_, x)| *x);
    v
}

fn guards(sdk: &Sdk) -> Result<Vec<(u32, &str)>> {
    let mut v = Vec::new();
    for (k, name) in &sdk.log.guard_kinds {
        let id: u32 = k
            .parse()
            .map_err(|_| err!("{SOURCE}: guard_kinds key {k} is not a number"))?;
        v.push((id, name.as_str()));
    }
    v.sort();
    Ok(v)
}

/// The module states of `[load.state]`, name to code.
fn states_of(sdk: &Sdk) -> BTreeMap<String, u8> {
    sdk.load
        .state
        .iter()
        .map(|(n, s)| (n.clone(), s.code))
        .collect()
}

/// One `code: (name, text),` line of a Python status table (expanded when it is wider than `PY_WIDTH`).
fn py_status(s: &mut String, name: &str, st: &Status) {
    let one = format!("    {}: ({name:?}, {:?}),", st.code, st.text);
    if one.chars().count() <= PY_WIDTH {
        s.push_str(&one);
        s.push('\n');
    } else {
        let _ = writeln!(
            s,
            "    {}: (\n        {name:?},\n        {:?},\n    ),",
            st.code, st.text
        );
    }
}

/// The limit kinds of a pool, by name: the one list the Python and TypeScript tables are written from.
const LIMIT_KINDS: [(&str, u8); 5] = [
    ("FORMAT", dkheader::limit_kind::FORMAT),
    ("PHYSICAL", dkheader::limit_kind::PHYSICAL),
    ("BUDGET", dkheader::limit_kind::BUDGET),
    ("SLOTS", dkheader::limit_kind::SLOTS),
    ("INTERNAL", dkheader::limit_kind::INTERNAL),
];

/// The `[handle] services` that the runtime image provides itself: those that are not a `[[service]]` supplied by a `.dks`.
fn runtime_service_names(sdk: &Sdk) -> Vec<&str> {
    sdk.handle
        .services
        .iter()
        .map(String::as_str)
        .filter(|n| !sdk.service.iter().any(|d| d.name == *n))
        .collect()
}

/// `packages/dkbulk/src/gen_bulk.rs`: the bulk link's numbers (statuses of the upload protocol as `E_*`, load results as `L_*`, both `i16`).
fn rust_bulk(sdk: &Sdk) -> String {
    let b = &sdk.protocol.bulk;
    let mut s = format!("// {HEADER}\n\n#![allow(dead_code)]\n\n");
    let _ = writeln!(s, "pub const MAGIC: [u8; 4] = *b{:?};", b.magic);
    let _ = writeln!(s, "pub const REPLY_FLAG: u8 = {:#04x};", b.reply_flag);
    let _ = writeln!(s, "pub const HEADER: usize = {};", b.header);
    let _ = writeln!(s, "pub const DATA_MAX: usize = {};", b.data_max);
    let _ = writeln!(s, "pub const ALIGN: usize = {};", b.align);
    let _ = writeln!(s, "pub const VID: u16 = {:#06x};", b.vid);
    let _ = writeln!(s, "pub const CLASS: u8 = {:#04x};", b.class);
    let _ = writeln!(s, "pub const PACKET: usize = {};", b.packet);
    let _ = writeln!(s, "pub const NONCE_LEN: usize = {};", b.nonce_len);
    let _ = writeln!(s, "pub const FRAME_SLACK: usize = {};", b.frame_slack);
    for (n, v) in by_value(&b.commands) {
        let _ = writeln!(s, "pub const CMD_{n}: u8 = {v:#04x};");
    }
    for (n, v) in by_value(&b.flags) {
        let _ = writeln!(s, "pub const FLAG_{n}: u16 = {v:#06x};");
    }
    for (n, st) in by_code(&sdk.protocol.status) {
        let _ = writeln!(s, "pub const {n}: i16 = {};", st.code);
    }
    for (n, st) in by_code(&sdk.load.status) {
        let _ = writeln!(s, "pub const L_{n}: i16 = {};", st.code);
    }
    s
}

/// `packages/dk-session/src/gen_bulk.ts`: the same numbers for the TypeScript link, as Prettier prints them.
fn ts_bulk(sdk: &Sdk) -> String {
    let b = &sdk.protocol.bulk;
    let mut s = format!("// {HEADER}\n\n");
    let _ = writeln!(s, "export const BULK_MAGIC = '{}';", b.magic);
    let _ = writeln!(s, "export const BULK_REPLY_FLAG = {:#04x};", b.reply_flag);
    let _ = writeln!(s, "export const BULK_HEADER = {};", b.header);
    let _ = writeln!(s, "export const BULK_DATA_MAX = {};", b.data_max);
    let _ = writeln!(s, "export const BULK_ALIGN = {};", b.align);
    let _ = writeln!(s, "export const BULK_VID = {:#06x};", b.vid);
    let _ = writeln!(s, "export const BULK_CLASS = {:#04x};", b.class);
    let _ = writeln!(s, "export const BULK_PACKET = {};", b.packet);
    let _ = writeln!(s, "export const BULK_NONCE_LEN = {};", b.nonce_len);
    let _ = writeln!(s, "export const BULK_FRAME_SLACK = {};", b.frame_slack);
    s.push_str("\nexport const BULK_CMD = {\n");
    for (n, v) in by_value(&b.commands) {
        let _ = writeln!(s, "  {n}: {v:#04x},");
    }
    s.push_str("} as const;\n\n/** Bits of the `flags` word of a request header. */\nexport const BULK_FLAG = {\n");
    for (n, v) in by_value(&b.flags) {
        let _ = writeln!(s, "  {n}: {v:#06x},");
    }
    s.push_str("} as const;\n\n/** Reply statuses: the upload protocol's (`[protocol.status]`) and the load results (`[load.status]`, `L_` prefix). */\nexport const BULK_STATUS = {\n");
    for (n, st) in by_code(&sdk.protocol.status) {
        let _ = writeln!(s, "  {n}: {},", st.code);
    }
    for (n, st) in by_code(&sdk.load.status) {
        let _ = writeln!(s, "  L_{n}: {},", st.code);
    }
    s.push_str("} as const;\n");
    s
}

/// A single-quoted TypeScript string (Prettier's choice when the text has no single quote).
fn ts_str(text: &str) -> String {
    if text.contains('\'') {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        format!("'{}'", text.replace('\\', "\\\\"))
    }
}

fn python(sdk: &Sdk) -> Result<String> {
    let mut s = format!("# {HEADER}\n\n");
    let rv = runtime_parts(sdk)?;
    let _ = writeln!(s, "RUNTIME_VERSION = ({}, {}, {})", rv.0, rv.1, rv.2);
    let _ = writeln!(s, "RUNTIME_PACKED = 0x{:06X}\n", pack_runtime(rv));
    s.push_str("KINDS: dict[int, tuple[str, tuple[str, str, str, str, str]]] = {\n");
    for k in &sdk.log.kind {
        let args: Vec<String> = k.args.iter().map(|a| format!("{a:?}")).collect();
        let args = args.join(", ");
        let one = format!("    {}: ({:?}, ({args})),", k.id, k.name);
        if one.chars().count() <= PY_WIDTH {
            s.push_str(&one);
            s.push('\n');
        } else {
            let _ = writeln!(
                s,
                "    {}: (\n        {:?},\n        ({args}),\n    ),",
                k.id, k.name
            );
        }
    }
    s.push_str("}\n");
    let g: Vec<String> = guards(sdk)?
        .iter()
        .map(|(id, n)| format!("{id}: {n:?}"))
        .collect();
    let one = format!("GUARD_KINDS: dict[int, str] = {{{}}}", g.join(", "));
    if one.chars().count() <= PY_WIDTH {
        let _ = writeln!(s, "{one}");
    } else {
        s.push_str("GUARD_KINDS: dict[int, str] = {\n");
        for e in &g {
            let _ = writeln!(s, "    {e},");
        }
        s.push_str("}\n");
    }
    let l = &sdk.log;
    for (n, v) in [
        ("F_ERROR", l.f_error),
        ("F_KEEP", l.f_keep),
        ("LEVEL_SHIFT", l.level_shift),
        ("LEVEL_MASK", l.level_mask),
        ("SOURCE_SHIFT", l.source_shift),
        ("SOURCE_MASK", l.source_mask),
    ] {
        let _ = writeln!(s, "{n} = {v}");
    }
    let levels: Vec<String> = LEVELS.iter().map(|n| format!("{n:?}")).collect();
    let _ = writeln!(s, "LEVELS = ({})", levels.join(", "));
    Ok(s)
}

/// `sdk/dsp/contract/dk_machine.inc`: `#define` lines, decimal values (the assembler upper-cases macro text, which breaks `0x` literals).
fn machine_inc(sdk: &Sdk) -> String {
    let m = &sdk.machine;
    let mut s = format!(
        "// {HEADER}\n// Decimal values: the assembler upper-cases macro text, which breaks `0x` literals after `+`.\n// The C view is sdk/include/dk/machines/gen/machine.h.\n"
    );
    for c in &m.consts {
        let _ = writeln!(s, "#define {} {}", c.name, c.value);
    }
    for (prefix, fields) in [("IN", &m.voice_in), ("DESC", &m.desc)] {
        for (i, f) in fields.iter().enumerate() {
            let _ = writeln!(s, "#define DK_{prefix}_{} {}", f.to_uppercase(), i * 4);
        }
        let _ = writeln!(s, "#define DK_{prefix}_BYTES {}", fields.len() * 4);
        for (i, f) in fields.iter().enumerate() {
            let _ = writeln!(s, "#define DK_{prefix}_W_{} {i}", f.to_uppercase());
        }
        let _ = writeln!(s, "#define DK_{prefix}_WORDS {}", fields.len());
    }
    s
}

/// `sdk/dsp/contract/dk_fx.inc`: the same form as `dk_machine.inc` (`DK_FX_IN_*`, `DK_FX_DESC_*`).
fn fx_inc(sdk: &Sdk) -> String {
    let m = &sdk.fx;
    let mut s = format!(
        "// {HEADER}\n// Decimal values: the assembler upper-cases macro text, which breaks `0x` literals after `+`.\n// The C view is sdk/include/dk/fx/gen/fx.h. Do not include it together with dk_machine.inc (DK_BLOCK is in both).\n"
    );
    for c in &m.consts {
        let _ = writeln!(s, "#define {} {}", c.name, c.value);
    }
    for (prefix, fields) in [("IN", &m.fx_in), ("DESC", &m.desc)] {
        for (i, f) in fields.iter().enumerate() {
            let _ = writeln!(s, "#define DK_FX_{prefix}_{} {}", f.to_uppercase(), i * 4);
        }
        let _ = writeln!(s, "#define DK_FX_{prefix}_BYTES {}", fields.len() * 4);
        for (i, f) in fields.iter().enumerate() {
            let _ = writeln!(s, "#define DK_FX_{prefix}_W_{} {i}", f.to_uppercase());
        }
        let _ = writeln!(s, "#define DK_FX_{prefix}_WORDS {}", fields.len());
    }
    s
}

/// The column limit of the C sources (.clang-format).
const C_COLUMNS: usize = 100;

/// A `/** */` comment at `indent`, wrapped at [`C_COLUMNS`]; a word longer than a line stays whole.
fn c_doc(indent: &str, text: &str) -> String {
    let mut out = String::new();
    let mut line = format!("{indent}/**");
    for (i, word) in text.split_whitespace().enumerate() {
        // the closer " */" must fit behind the last word
        if i > 0 && line.len() + 1 + word.len() + 3 > C_COLUMNS {
            out.push_str(&line);
            out.push('\n');
            line = format!("{indent}   ");
        }
        line.push(' ');
        line.push_str(word);
    }
    out.push_str(&line);
    out.push_str(" */");
    out
}

/// The doc comment of an enum type of a contract's numbers.
fn enum_doc(ty: &str) -> &'static str {
    match ty {
        "dk_status" => "What the `render` call of a machine returns.",
        "dk_param_kind" => "How a machine reads the knob word of a parameter.",
        "dk_fx_status" => "What the `process` call of an effect returns.",
        _ => unreachable!("an enum with no doc: {ty}"),
    }
}

/// The C header of a contract's numbers: guarded `#define` lines, then the enums, then the byte and word offsets of the fields.
/// `enums` lists (type name, test for the names of its members); the other constants are macros. The values are the ones of the
/// `.inc` file; a `_MAGIC` is printed in hex and `DK_LEVEL_BOUND_BITS` also as the float `DK_LEVEL_BOUND`.
fn c_consts(
    file: &str,
    purpose: &str,
    guard: &str,
    consts: &[MachineConst],
    enums: &[(&str, fn(&str) -> bool)],
    prefix: &str,
    structs: [(&str, &[String]); 2],
) -> String {
    let mut s = format!(
        "/**\n * @file {file}\n *\n * {purpose} */\n/* {HEADER} */\n#ifndef {guard}\n#define {guard}\n\n"
    );
    let in_enum = |n: &str| enums.iter().any(|(_, f)| f(n));
    for c in consts.iter().filter(|c| !in_enum(&c.name)) {
        if let Some(d) = &c.doc {
            let _ = writeln!(s, "/** {d} */");
        }
        if c.name.ends_with("_MAGIC") {
            let _ = writeln!(s, "#define {} 0x{:08x}u", c.name, c.value);
        } else {
            let _ = writeln!(s, "#define {} {}", c.name, c.value);
        }
        if c.name == "DK_LEVEL_BOUND_BITS" {
            let _ = writeln!(s, "#define DK_LEVEL_BOUND {:?}f", f32::from_bits(c.value));
        }
    }
    for (ty, f) in enums {
        for c in consts.iter().filter(|c| f(&c.name) && c.name == "DK_OK") {
            // <dk/core/module.h> defines DK_OK as a macro of the same value; the enumerator below takes over.
            let _ = writeln!(s, "\n#undef {}", c.name);
        }
        let _ = writeln!(s, "\n/** {} */\ntypedef enum {{", enum_doc(ty));
        for c in consts.iter().filter(|c| f(&c.name)) {
            if let Some(d) = &c.doc {
                let _ = writeln!(s, "    /** {d} */");
            }
            let _ = writeln!(s, "    {} = {},", c.name, c.value);
        }
        let _ = writeln!(s, "}} {ty};");
    }
    s.push('\n');
    for (name, fields) in structs {
        for (i, f) in fields.iter().enumerate() {
            let _ = writeln!(s, "#define {prefix}{name}_{} {}", f.to_uppercase(), i * 4);
        }
        let _ = writeln!(s, "#define {prefix}{name}_BYTES {}", fields.len() * 4);
        for (i, f) in fields.iter().enumerate() {
            let _ = writeln!(s, "#define {prefix}{name}_W_{} {i}", f.to_uppercase());
        }
        let _ = writeln!(s, "#define {prefix}{name}_WORDS {}", fields.len());
    }
    let _ = writeln!(s, "\n#endif /* {guard} */");
    s
}

/// The ids no module has (`[limits.format] reserved_module_*`): (generated name, words).
fn reserved_modules(sdk: &Sdk) -> [(&'static str, &[String]); 2] {
    let f = &sdk.limits.format;
    [
        ("RESERVED_MODULE_AUTHORS", &f.reserved_module_authors),
        ("RESERVED_MODULE_NAMES", &f.reserved_module_names),
    ]
}

/// `sdk/include/dk/shared/limits.h`: the format limits as C `#define`s, `DK_` plus the generated name (`DK_ARENA_HDR`).
fn limits_h(sdk: &Sdk) -> String {
    let mut s = format!(
        "/**\n * @file dk/shared/limits.h\n *\n * These are the limits and constants of the module file format. */\n/* {HEADER} */\n#ifndef DK_GEN_LIMITS_H\n#define DK_GEN_LIMITS_H\n\n"
    );
    for (n, v) in format_limits(sdk) {
        let _ = writeln!(s, "#define DK_{n} {v}");
    }
    let f = &sdk.limits.format;
    for (p, list) in [
        ("MODULE_TYPE", &f.module_type),
        ("MODULE_CATEGORY", &f.module_category),
    ] {
        for v in list {
            let _ = writeln!(s, "#define DK_{p}_{} {}", identity_const(&v.name), v.value);
        }
    }
    for (n, v) in shortcut_limits(sdk).into_iter().chain(menu_row_limits(sdk)) {
        let _ = writeln!(s, "#define DK_{n} {v}");
    }
    for (n, v) in &sdk.limits.module_declaration {
        let _ = writeln!(s, "#define DK_{} {v}", n.to_uppercase());
    }
    s.push_str("\n#endif /* DK_GEN_LIMITS_H */\n");
    s
}

/// `sdk/include/dk/shared/module_words.h`: the words of the module types and categories as lookups. A value that is not declared gives `"?"`.
fn module_words_h(sdk: &Sdk) -> String {
    let mut s = format!(
        "/**\n * @file dk/shared/module_words.h\n *\n * These functions give the words and tags for the type and the category of a module. */\n/* {HEADER} */\n#ifndef DK_MODULE_WORDS_H\n#define DK_MODULE_WORDS_H\n\n#include <stdint.h>\n\n#include \"dk/shared/limits.h\"\n"
    );
    let f = &sdk.limits.format;
    for (m, list) in [("type", &f.module_type), ("category", &f.module_category)] {
        let c = m.to_uppercase();
        for (what, field) in [("word", 0), ("tag", 1)] {
            let _ = writeln!(
                s,
                "\n/** The {what} of a module {m} value. */\nstatic inline const char *dk_module_{m}_{what}(uint8_t value)\n{{\n    switch (value) {{"
            );
            for v in list {
                let text = if field == 0 { &v.word } else { &v.tag };
                let _ = writeln!(
                    s,
                    "    case DK_MODULE_{c}_{}:\n        return \"{text}\";",
                    identity_const(&v.name)
                );
            }
            s.push_str("    default:\n        return \"?\";\n    }\n}\n");
        }
    }
    s.push_str("\n#endif /* DK_MODULE_WORDS_H */\n");
    s
}

/// `packages/dk-session/src/gen_module_words.ts`: the module types and categories with their words, as Prettier prints them.
fn ts_module_words(sdk: &Sdk) -> String {
    let mut s = format!("// {HEADER}\n\n");
    let f = &sdk.limits.format;
    for (m, list) in [
        ("MODULE_TYPES", &f.module_type),
        ("MODULE_CATEGORIES", &f.module_category),
    ] {
        let _ = writeln!(
            s,
            "/** The declared values, in display and sort order. */\nexport const {m} = ["
        );
        for v in list {
            let _ = writeln!(
                s,
                "  {{ name: {}, value: {}, word: {}, tag: {} }},",
                ts_str(&v.name),
                v.value,
                ts_str(&v.word),
                ts_str(&v.tag)
            );
        }
        s.push_str("] as const;\n\n");
    }
    s.truncate(s.trim_end().len());
    s.push('\n');
    s
}

/// The C name of a status: `DK_E_` plus the name without its `E_`. The protocol status that repeats a load status name
/// (`E_READ`) gets the suffix `_PROTO`.
fn status_name(sdk: &Sdk, protocol: bool, n: &str) -> String {
    let base = n.strip_prefix("E_").unwrap_or(n);
    if protocol && sdk.load.status.contains_key(n) {
        format!("DK_E_{base}_PROTO")
    } else {
        format!("DK_E_{base}")
    }
}

/// `sdk/include/dk/core/status.h`: the status codes of `[load.status]` and `[protocol.status]` as `DK_E_*`.
///
/// The status codes (here) and the log kinds (`log_kinds_h`) are C enums: nothing preprocesses them (no `#if`, no assembler, no bindgen reads these two headers), and
/// a debugger and `-Wswitch` see the names. Every other generated group stays a `#define`: the keys are `DK_KEY_*` macros in `module_ids.h` (`modgen.rs`) and in `keys.h`
/// (`devgen.rs`), and an enumerator of the same name would be replaced by the macro of the module that includes both; the offsets, limits and `.inc` numbers are
/// read by the assembler or are unsigned (`0x..u`), which an enum (`int`) would change.
fn status_h(sdk: &Sdk) -> String {
    let mut s = format!(
        "/**\n * @file dk/core/status.h\n *\n * The status codes are the results of loading, of module calls and of uploads. */\n/* {HEADER} */\n#ifndef DK_CORE_STATUS_H\n#define DK_CORE_STATUS_H\n"
    );
    for (title, protocol, table) in [
        (
            "Results of loading and of module calls",
            false,
            &sdk.load.status,
        ),
        ("Replies of the upload commands", true, &sdk.protocol.status),
    ] {
        let _ = writeln!(s, "\n/** {title}. */\nenum {{");
        for (n, st) in by_code(table) {
            let text = st.text.replace("*/", "* /");
            let _ = writeln!(
                s,
                "    {} = {}, /**< {text} */",
                status_name(sdk, protocol, n),
                st.code
            );
        }
        s.push_str("};\n");
    }
    s.push_str("\n#endif /* DK_CORE_STATUS_H */\n");
    s
}

/// The field names that the generated layouts, `dsp/sample/pool.inc` and the runtime's `Strack` rely on.
const POOL_ENTRY_NAMES: [&str; 8] = [
    "ready", "token", "frames", "rate", "channels", "fmt", "base_l", "base_r",
];
const POOL_CTL_NAMES: [&str; 3] = ["closed", "count", "fault"];

fn sample_checked(sdk: &Sdk) -> Result<&SampleToml> {
    let m = &sdk.sample;
    if m.pool_entries == 0 || m.pool_ctl.len() > m.pool_ctl_words as usize {
        return Err(err!(
            "{SOURCE}: [sample] pool_entries is 0 or pool_ctl is longer than pool_ctl_words"
        ));
    }
    for (key, names, want) in [
        ("pool_entry", &m.pool_entry, &POOL_ENTRY_NAMES[..]),
        ("pool_ctl", &m.pool_ctl, &POOL_CTL_NAMES[..]),
    ] {
        let mut sorted: Vec<&str> = names.iter().map(String::as_str).collect();
        sorted.sort_unstable();
        let mut want: Vec<&str> = want.to_vec();
        want.sort_unstable();
        if sorted != want {
            return Err(err!(
                "{SOURCE}: [sample] {key} must name exactly {want:?} (each once, in any order): the layout asserts, pool.inc and the runtime use them"
            ));
        }
    }
    Ok(m)
}

/// `sdk/include/dk/sample/gen/sample.h`: the sample pool numbers as C `#define`s.
fn sample_h(sdk: &Sdk) -> Result<String> {
    let m = sample_checked(sdk)?;
    let mut s = format!(
        "/**\n * @file dk/sample/gen/sample.h\n *\n * These constants are the sizes and the layout of the sample pool. */\n/* {HEADER} */\n#ifndef DK_GEN_SAMPLE_H\n#define DK_GEN_SAMPLE_H\n\n"
    );
    let _ = writeln!(s, "#define DK_SAMPLE_PEAK_BINS {}u", m.peak_bins);
    let _ = writeln!(s, "#define DK_SAMPLE_WINDOW_MAX {}u", m.window_max);
    let _ = writeln!(s, "#define DK_SAMPLE_POOL_ENTRIES {}u", m.pool_entries);
    let _ = writeln!(
        s,
        "#define DK_SAMPLE_POOL_ENTRY_WORDS {}u",
        m.pool_entry.len()
    );
    for (i, f) in m.pool_entry.iter().enumerate() {
        let _ = writeln!(s, "#define DK_SAMPLE_POOL_W_{} {i}u", f.to_uppercase());
    }
    for (i, f) in m.pool_ctl.iter().enumerate() {
        let _ = writeln!(s, "#define DK_SAMPLE_POOL_CTL_{} {i}u", f.to_uppercase());
    }
    let _ = writeln!(s, "#define DK_SAMPLE_POOL_CTL_WORDS {}u", m.pool_ctl_words);
    s.push_str("\n#endif /* DK_GEN_SAMPLE_H */\n");
    Ok(s)
}

/// `sdk/dsp/contract/dk_sample_pool.inc`: the word offsets of `dk_sample_pool_entry` and of the control set, decimal.
fn sample_inc(sdk: &Sdk) -> Result<String> {
    let m = sample_checked(sdk)?;
    let mut s = format!(
        "// {HEADER}\n// The C view is sdk/include/dk/sample/gen/sample.h.\n#ifndef DK_SAMPLE_POOL_LAYOUT_INC\n#define DK_SAMPLE_POOL_LAYOUT_INC\n"
    );
    for (i, f) in m.pool_entry.iter().enumerate() {
        let _ = writeln!(s, "#define DK_SAMPLE_POOL_W_{} {i}", f.to_uppercase());
    }
    let _ = writeln!(s, "#define DK_SAMPLE_POOL_ENTRIES {}", m.pool_entries);
    let _ = writeln!(
        s,
        "#define DK_SAMPLE_POOL_ENTRY_WORDS {}",
        m.pool_entry.len()
    );
    for (i, f) in m.pool_ctl.iter().enumerate() {
        let _ = writeln!(s, "#define DK_SAMPLE_POOL_CTL_{} {i}", f.to_uppercase());
    }
    let _ = writeln!(s, "#define DK_SAMPLE_POOL_CTL_WORDS {}", m.pool_ctl_words);
    s.push_str("#endif\n");
    Ok(s)
}

/// `sdk/dsp/contract/dk_stub.inc`: the slot offsets of the hook stubs, decimal. Part of the service ABI hash (`SVC_ABI_FILES`).
fn stub_inc(sdk: &Sdk) -> Result<String> {
    let d = &sdk.dsp.slots;
    sdk.dsp.reply.check(
        d.all().count(),
        d.words,
        sdk.limits.max.machine_rows,
        sdk.limits.max.fx_slots,
    )?;
    if d.all().count() as u32 > d.words {
        return Err(err!(
            "[dsp.slots]: {} names for {} words",
            d.all().count(),
            d.words
        ));
    }
    let mut s = format!(
        "// {HEADER}\n// The contract between the hook stubs of the image and the dispatch code of a service (docs/plans/runtime-and-services.md, R12-8).\n//\n// A hook site of the image keeps a stub. The stub reads one slot, a word of core/dsp-link's slot block (`_dl_slots`, window 0 words 0 to {} of the link). A slot of 0\n// means that no service owns the site: the stub runs the displaced instruction and the stock path. Any other value is the pc of the service's dispatch entry. The stub\n// then saves the registers it pins in image words, pins M13 = 0 and jumps with `JUMP (M13, I12)`. The entry restores the saved registers first, so the dispatch code\n// sees the registers as the firmware left them at the hook. DK_SLOT_* are byte offsets into `_dl_slots`. Decimal values: the assembler upper-cases macro text.\n#ifndef DK_STUB_INC\n#define DK_STUB_INC\n",
        d.words - 1
    );
    let _ = writeln!(s, "#define DK_SLOTS {}", d.words);
    let _ = writeln!(s, "#define DK_SLOT_BYTES {}", 4 * d.words);
    for (i, n) in d.names.iter().enumerate() {
        let _ = writeln!(s, "#define DK_SLOT_{} {}", n.to_uppercase(), 4 * i);
    }
    s.push_str("#endif\n");
    Ok(s)
}

/// `sdk/dsp/contract/dk_image_slots.inc`: the slot offsets that only flashed code reads. Not part of the service ABI hash.
fn image_slots_inc(sdk: &Sdk) -> String {
    let d = &sdk.dsp.slots;
    let mut s = format!(
        "// {HEADER}\n// The slots of core/dsp-link's slot block that only flashed code reads (`[dsp.slots] image` of sdk/decl). A service fills them by name and reads\n// no offset, so a new one leaves the service ABI as it is. Byte offsets into `_dl_slots`.\n#ifndef DK_IMAGE_SLOTS_INC\n#define DK_IMAGE_SLOTS_INC\n"
    );
    for (i, n) in d.image.iter().enumerate() {
        let _ = writeln!(
            s,
            "#define DK_SLOT_{} {}",
            n.to_uppercase(),
            4 * (d.names.len() + i)
        );
    }
    s.push_str("#endif\n");
    s
}

/// `sdk/include/dk/machines/gen/machine_consts.h`: the numbers of `sdk/include/dk/machines/gen/machine.h`.
fn machine_consts_h(sdk: &Sdk) -> String {
    let m = &sdk.machine;
    c_consts(
        "dk/machines/gen/machine_consts.h",
        "These are the constants of the machine contract: limits, result codes and struct offsets.",
        "DK_GEN_MACHINE_CONSTS_H",
        &m.consts,
        &[
            ("dk_status", is_machine_status),
            ("dk_param_kind", is_param_kind),
        ],
        "DK_",
        [("IN", m.voice_in.as_slice()), ("DESC", m.desc.as_slice())],
    )
}

/// `sdk/include/dk/fx/gen/fx_consts.h`: the numbers of `sdk/include/dk/fx/gen/fx.h`.
fn fx_consts_h(sdk: &Sdk) -> String {
    let m = &sdk.fx;
    c_consts(
        "dk/fx/gen/fx_consts.h",
        "These are the constants of the effect contract: limits, result codes and struct offsets.",
        "DK_GEN_FX_CONSTS_H",
        &m.consts,
        &[("dk_fx_status", is_fx_status)],
        "DK_FX_",
        [("IN", m.fx_in.as_slice()), ("DESC", m.desc.as_slice())],
    )
}

fn is_machine_status(n: &str) -> bool {
    n == "DK_OK" || n == "DK_DONE"
}

fn is_param_kind(n: &str) -> bool {
    n.starts_with("DK_P_")
}

fn is_fx_status(n: &str) -> bool {
    n == "DK_FX_OK"
}

// ---- the imports and the typed C views -------------------------------------------------------------------

const BASES: [&str; 10] = [
    "u8", "u16", "u32", "i8", "i16", "i32", "bool", "void", "char", "float",
];
/// The import name field of the runtime's table is 32 bytes (as in the .dkm), NUL-terminated.
const IMPORT_NAME_MAX: usize = 31;

/// A type of a signature: `const`, a base, the number of `*`; `td` marks a name of `[handle.callbacks]` (a function type).
#[derive(Clone)]
pub(crate) struct Ty {
    pub(crate) is_const: bool,
    pub(crate) base: String,
    pub(crate) ptr: usize,
    pub(crate) td: bool,
}

pub(crate) struct Sig {
    pub(crate) ret: Ty,
    pub(crate) args: Vec<(Ty, String)>,
}

/// A field of a typed struct view: type, name, doc.
struct CField(Ty, String, String);

/// The typed view of a contract: the two structs and the entry points (name, signature, doc).
struct View {
    input: Vec<CField>,
    desc: Vec<CField>,
    fns: Vec<(String, Sig, String)>,
}

pub(crate) fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !s.starts_with(|c: char| c.is_ascii_digit())
}

/// `u8 *out` -> (`u8 *`, `out`); the name is empty when the text ends in `*` or a space-free type.
fn split_name(s: &str) -> (&str, &str) {
    let s = s.trim();
    let i = s
        .char_indices()
        .rev()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_'))
        .map_or(0, |(i, c)| i + c.len_utf8());
    (s[..i].trim(), &s[i..])
}

fn parse_ty(what: &str, s: &str, types: &BTreeMap<String, String>, extra: &[&str]) -> Result<Ty> {
    let ptr = s.matches('*').count();
    let words: Vec<&str> = s
        .split(|c: char| c == '*' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .collect();
    let (is_const, base) = match words.as_slice() {
        ["const", b] => (true, *b),
        [b] => (false, *b),
        _ => return Err(err!("{SOURCE}: {what}: bad type {s:?}")),
    };
    let td = types.contains_key(base);
    if !(td || BASES.contains(&base) || extra.contains(&base)) {
        return Err(err!("{SOURCE}: {what}: unknown type {base:?}"));
    }
    Ok(Ty {
        is_const,
        base: base.to_string(),
        ptr,
        td,
    })
}

/// A signature `<ret> [name](<type> <name>, ...)`: the name of the function when there is one.
pub(crate) fn parse_fn(
    what: &str,
    s: &str,
    types: &BTreeMap<String, String>,
    extra: &[&str],
) -> Result<(Option<String>, Sig)> {
    let (Some(open), true) = (s.find('('), s.trim_end().ends_with(')')) else {
        return Err(err!("{SOURCE}: {what}: {s:?} is not a signature"));
    };
    let head = s[..open].trim();
    let inner = s.trim_end();
    let inner = &inner[open + 1..inner.len() - 1];
    let (t, n) = split_name(head);
    let type_word =
        |w: &str| w == "const" || BASES.contains(&w) || types.contains_key(w) || extra.contains(&w);
    let (rt, name) = if !n.is_empty() && !type_word(n) {
        (t, Some(n.to_string()))
    } else {
        (head, None)
    };
    let ret = parse_ty(what, rt, types, extra)?;
    let mut args = Vec::new();
    if !inner.trim().is_empty() {
        for a in inner.split(',') {
            let (t, n) = split_name(a);
            if t.is_empty() || !is_ident(n) {
                return Err(err!(
                    "{SOURCE}: {what}: argument {a:?} needs a type and a name"
                ));
            }
            args.push((parse_ty(what, t, types, extra)?, n.to_string()));
        }
    }
    Ok((name, Sig { ret, args }))
}

fn camel(s: &str) -> String {
    s.split('_')
        .filter(|p| !p.is_empty())
        .map(|p| p[..1].to_uppercase() + &p[1..])
        .collect()
}

fn rust_ty(t: &Ty) -> String {
    let base = match t.base.as_str() {
        "u8" | "char" => "u8".to_string(),
        "void" if t.ptr > 0 => "u8".to_string(),
        "void" => "()".to_string(),
        "bool" => "bool".to_string(),
        "float" => "f32".to_string(),
        b if t.ptr > 0 && b.starts_with("dk_") => "u8".to_string(),
        // a struct passed by value: the SDK crate defines it
        b if b.starts_with("dk_") && !t.td => format!("crate::{b}"),
        b if t.td => {
            if t.ptr == 0 {
                return format!("Option<{}>", camel(b));
            }
            camel(b)
        }
        b => b.to_string(),
    };
    let mut s = base;
    for i in 0..t.ptr {
        s = format!(
            "*{} {s}",
            if i == 0 && t.is_const { "const" } else { "mut" }
        );
    }
    s
}

/// A parameter name as Rust text: `fn` is a keyword there.
fn rust_name(n: &str) -> String {
    if n == "fn" {
        "r#fn".to_string()
    } else {
        n.to_string()
    }
}

/// `unsafe extern "C" fn(a: u32) -> i32` (the result is left out for `void`).
pub(crate) fn rust_fn(sig: &Sig) -> String {
    let args: Vec<String> = sig
        .args
        .iter()
        .map(|(t, n)| format!("{}: {}", rust_name(n), rust_ty(t)))
        .collect();
    let ret = if sig.ret.base == "void" && sig.ret.ptr == 0 {
        String::new()
    } else {
        format!(" -> {}", rust_ty(&sig.ret))
    };
    format!("unsafe extern \"C\" fn({}){ret}", args.join(", "))
}

fn c_ty(t: &Ty) -> String {
    let base = match t.base.as_str() {
        "u8" => "uint8_t".to_string(),
        "u16" => "uint16_t".to_string(),
        "u32" => "uint32_t".to_string(),
        "i8" => "int8_t".to_string(),
        "i16" => "int16_t".to_string(),
        "i32" => "int32_t".to_string(),
        "bool" => "_Bool".to_string(),
        b if t.td => format!("dk_{b}"),
        b => b.to_string(),
    };
    let ptr = t.ptr + usize::from(t.td);
    let mut s = String::new();
    if t.is_const {
        s.push_str("const ");
    }
    s.push_str(&base);
    if ptr > 0 {
        s.push(' ');
        s.push_str(&"*".repeat(ptr));
    }
    s
}

/// A C declaration of `name` with type `t` (the `*` binds to the name).
pub(crate) fn c_decl(t: &Ty, name: &str) -> String {
    let s = c_ty(t);
    if s.ends_with('*') {
        format!("{s}{name}")
    } else {
        format!("{s} {name}")
    }
}

pub(crate) fn c_args(sig: &Sig) -> String {
    if sig.args.is_empty() {
        return "void".to_string();
    }
    let a: Vec<String> = sig.args.iter().map(|(t, n)| c_decl(t, n)).collect();
    a.join(", ")
}

/// The `[handle.callbacks]`: (name, signature). Their names end in `_fn`.
fn callback_types(sdk: &Sdk) -> Result<Vec<(&String, Sig)>> {
    let none = BTreeMap::new();
    let handles: Vec<&str> = sdk.handle.types.iter().map(String::as_str).collect();
    let mut v = Vec::new();
    for (n, s) in &sdk.handle.callbacks {
        let what = format!("[handle.callbacks] {n}");
        let (name, sig) = parse_fn(&what, s, &none, &handles)?;
        if name.is_some() || !is_ident(n) || !n.ends_with("_fn") || BASES.contains(&n.as_str()) {
            return Err(err!(
                "{SOURCE}: {what}: bad name (it ends in _fn) or signature"
            ));
        }
        v.push((n, sig));
    }
    Ok(v)
}

/// The imports with their signatures, checked; a test-only import is left out (it is in no generated output but the export list of its service file).
fn imports(sdk: &Sdk) -> Result<Vec<(&Import, Option<Sig>)>> {
    imports_checked(sdk, false)
}

/// The imports with their signatures, checked; `with_test` keeps the test-only ones.
fn imports_checked(sdk: &Sdk, with_test: bool) -> Result<Vec<(&Import, Option<Sig>)>> {
    let mut v = Vec::new();
    let handles: Vec<&str> = sdk.handle.types.iter().map(String::as_str).collect();
    callback_types(sdk)?;
    let types: BTreeMap<String, String> = sdk.handle.callbacks.clone();
    for h in &sdk.handle.types {
        if !is_ident(h) || !h.starts_with("dk_") || BASES.contains(&h.as_str()) {
            return Err(err!("{SOURCE}: [handle] types: {h:?} is not a dk_ name"));
        }
    }
    for (i, im) in sdk.import.iter().enumerate() {
        let what = format!("[[import]] {}", im.name);
        if !is_ident(&im.name)
            || im.name.len() > IMPORT_NAME_MAX
            || sdk.import[..i].iter().any(|o| o.name == im.name)
        {
            return Err(err!(
                "{SOURCE}: {what}: bad name, over {IMPORT_NAME_MAX} bytes, or twice"
            ));
        }
        if im.doc.is_empty() || im.doc.contains("*/") {
            return Err(err!("{SOURCE}: {what}: needs a doc without a comment end"));
        }
        if !matches!(im.kind.as_deref(), None | Some("helper")) {
            return Err(err!("{SOURCE}: {what}: kind is helper"));
        }
        // every text that goes into a comment of the header
        let texts = [
            Some(&im.doc),
            im.since.as_ref(),
            im.context.as_ref(),
            im.requires.as_ref(),
            im.absent.as_ref(),
            im.returns.as_ref(),
            im.example.as_ref(),
        ];
        for text in texts.into_iter().flatten().chain(im.params.values()) {
            if text.contains("*/") {
                return Err(err!(
                    "{SOURCE}: {what}: a text that goes into the header's comment holds no comment end"
                ));
            }
        }
        let sig = match &im.sig {
            Some(s) => {
                let (name, sig) = parse_fn(&what, s, &types, &handles)?;
                if name.is_some() {
                    return Err(err!("{SOURCE}: {what}: a signature has no function name"));
                }
                Some(sig)
            }
            None if im.kind.as_deref() == Some("helper") => None,
            None => return Err(err!("{SOURCE}: {what}: needs a sig")),
        };
        for name in im.params.keys() {
            if !sig
                .iter()
                .any(|sig| sig.args.iter().any(|(_, arg)| arg == name))
            {
                return Err(err!(
                    "{SOURCE}: {what}: params has `{name}`, which is not a parameter of the sig"
                ));
            }
        }
        if let Some(a) = &im.absent {
            let Some(sig) = &sig else {
                return Err(err!("{SOURCE}: {what}: absent needs a sig"));
            };
            if im.requires.is_none() {
                return Err(err!("{SOURCE}: {what}: absent needs requires"));
            }
            let is_void = sig.ret.base == "void" && sig.ret.ptr == 0;
            let ok = if is_void {
                a == "void"
            } else if a == "missing" {
                sig.ret.base == "i32" && sig.ret.ptr == 0
            } else {
                a.parse::<i32>().is_ok()
            };
            if !ok {
                return Err(err!(
                    "{SOURCE}: {what}: absent {a:?} does not fit the return type (\"void\" for void, \"missing\" for i32, else a number)"
                ));
            }
        }
        match (&im.service, &im.since, &im.context) {
            (None, None, None) if im.kind.as_deref() == Some("helper") => {}
            (Some(svc), Some(since), Some(ctx)) => {
                if !sdk.handle.services.contains(svc) && !sdk.service.iter().any(|d| d.name == *svc)
                {
                    return Err(err!("{SOURCE}: {what}: unknown service {svc:?}"));
                }
                if !im.test && sdk.service.iter().any(|d| d.test && d.name == *svc) {
                    return Err(err!(
                        "{SOURCE}: {what}: {svc:?} is a test-only service, so its imports are `test = true`"
                    ));
                }
                if !sdk.handle.contexts.contains(ctx) {
                    return Err(err!("{SOURCE}: {what}: unknown context {ctx:?}"));
                }
                let v = parse_runtime(since)
                    .map_err(|e| err!("{SOURCE}: {what}: since {since:?}: {e}"))?;
                // a runtime-served import is bounded by the runtime version; a provided one by its service's version, which `tools/nx/service-versions.mjs` checks
                if v == 0 || (!im.provided && v > pack_runtime(runtime_parts(sdk)?)) {
                    return Err(err!(
                        "{SOURCE}: {what}: since {since:?} is not in 0.0.1 ..= [runtime] version"
                    ));
                }
                if sig.is_none() {
                    return Err(err!("{SOURCE}: {what}: a service import needs a sig"));
                }
            }
            _ => {
                return Err(err!(
                    "{SOURCE}: {what}: service, since and context are set together"
                ));
            }
        }
        if let Some(w) = &im.wrapper {
            if !im.provided || !is_ident(w) {
                return Err(err!(
                    "{SOURCE}: {what}: `wrapper` names a module of the service's dks/src and goes with `provided = true`"
                ));
            }
        } else if im.provided {
            if let Some((t, n)) = sig
                .iter()
                .flat_map(|sig| sig.args.iter())
                .find(|(t, _)| t.td)
            {
                return Err(err!(
                    "{SOURCE}: {what}: a pure wrapper cannot take the callback `{}` (argument `{n}`): write the function by hand and name its module in `wrapper`",
                    t.base
                ));
            }
        }
        if im.internal && (!im.provided || im.wrapper.is_none()) {
            return Err(err!(
                "{SOURCE}: {what}: `internal` goes with `provided = true` and a `wrapper`"
            ));
        }
        if with_test || !(im.test || im.internal) {
            v.push((im, sig));
        }
    }
    Ok(v)
}

/// The services provided by a `.dks` (the `[[service]]` rows) in the `sdk/decl` this crate was built with.
pub fn provider_services() -> std::collections::BTreeSet<String> {
    sdk_embedded().service.into_iter().map(|d| d.name).collect()
}

/// Whether a name's identity belongs to the runtime or the SDK, including a collision with an SDK service.
pub fn reserved_service(name: &str) -> bool {
    use dkheader::name_hash;
    let sdk = sdk_embedded();
    let hash = name_hash(name);
    ["runtime", crate::fwnames::PORT_SERVICE]
        .into_iter()
        .chain(sdk.handle.services.iter().map(String::as_str))
        .chain(sdk.service.iter().map(|d| d.name.as_str()))
        .any(|n| name_hash(n) == hash)
}

/// Whether an import's identity belongs to the SDK, including compiler helpers.
pub fn reserved_service_import(name: &str) -> bool {
    let hash = dkheader::name_hash(name);
    sdk_embedded()
        .import
        .iter()
        .any(|i| dkheader::name_hash(&i.name) == hash)
        || hash == dkheader::name_hash(dkrt_sdk::RESIDENT_QUERY_ENTRY)
        || name.starts_with("dkc_")
        || name.starts_with("dk_service_")
        || name.starts_with("dkrt_")
        || matches!(name, "dk_module" | "dk_svc_abi")
        || crate::fwnames::parse_import(name).is_some()
}

/// The functions the file of `service` exports: its `provided` imports (test-only ones too), in `sdk/decl` order.
pub fn provided_exports(service: &str) -> Vec<String> {
    sdk_embedded()
        .import
        .iter()
        .filter(|i| i.provided && i.service.as_deref() == Some(service))
        .map(|i| i.name.clone())
        .collect()
}

/// What the packer needs of a service import (`[[import]]` with `service`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportInfo {
    pub service: String,
    /// The import has a stub for an absent provider (`absent`): a module may load without it.
    pub optional: bool,
    /// The version that added it, packed major << 16 | minor << 8 | patch: of the runtime for an import the runtime image serves, of its service for a `provided` one.
    pub since: u32,
    pub context: String,
    /// A function of a service file (a `.dks`): its `since` is on the service's version scale, not the runtime's.
    pub provided: bool,
}

/// `service`, `since` and `context` of every import that has them (`[[import]]` with `service`) in the `sdk/decl` this crate was built with, by name.
/// A compiler helper (`memcpy`, ...) has none and is not in the map.
pub fn import_infos() -> BTreeMap<String, ImportInfo> {
    sdk_embedded()
        .import
        .iter()
        .filter_map(|i| match (&i.service, &i.since, &i.context) {
            (Some(s), Some(since), Some(c)) => Some((
                i.name.clone(),
                ImportInfo {
                    service: s.clone(),
                    optional: i.absent.is_some(),
                    since: parse_runtime(since).expect("parse checked since"),
                    context: c.clone(),
                    provided: i.provided,
                },
            )),
            _ => None,
        })
        .collect()
}

fn sdk_embedded() -> Sdk {
    parse(&decl::Decl::embedded().text().expect("sdk/decl reads")).expect("sdk/decl parses")
}

fn c_field(what: &str, entry: &str) -> Result<CField> {
    let (decl, doc) = entry.split_once(" // ").unwrap_or((entry, ""));
    let (t, n) = split_name(decl);
    if t.is_empty() || !is_ident(n) {
        return Err(err!("{SOURCE}: {what}: {entry:?} needs a type and a name"));
    }
    let ty = parse_ty(what, t, &BTreeMap::new(), &[])?;
    if !(ty.ptr > 0 || ["u32", "i32", "float"].contains(&ty.base.as_str())) {
        return Err(err!("{SOURCE}: {what}: {n} is not 4 bytes"));
    }
    Ok(CField(ty, n.to_string(), doc.to_string()))
}

/// A typed view `[machine.c]` / `[fx.c]`: the field names must equal the contract's name lists in order.
fn c_view(
    what: &str,
    c: &CView,
    input_names: &[String],
    desc_names: &[String],
    extra: &[&str],
) -> Result<View> {
    let fields = |kind: &str, list: &[String], names: &[String]| -> Result<Vec<CField>> {
        let what = format!("{what} {kind}");
        let v = list
            .iter()
            .map(|e| c_field(&what, e))
            .collect::<Result<Vec<_>>>()?;
        let got: Vec<&str> = v.iter().map(|f| f.1.as_str()).collect();
        let want: Vec<&str> = names.iter().map(String::as_str).collect();
        if got != want {
            return Err(err!(
                "{SOURCE}: {what}: the names {got:?} are not the name list {want:?}"
            ));
        }
        Ok(v)
    };
    let input = fields("input", &c.input, input_names)?;
    let desc = fields("desc", &c.desc, desc_names)?;
    let mut fns = Vec::new();
    for e in &c.fns {
        let (decl, doc) = e.split_once(" // ").unwrap_or((e, ""));
        let (name, sig) = parse_fn(&format!("{what} fns"), decl, &BTreeMap::new(), extra)?;
        let name = name.ok_or_else(|| err!("{SOURCE}: {what} fns: {e:?} needs a function name"))?;
        fns.push((name, sig, doc.to_string()));
    }
    Ok(View { input, desc, fns })
}

fn machine_view(sdk: &Sdk) -> Result<View> {
    let m = &sdk.machine;
    c_view("[machine.c]", &m.c, &m.voice_in, &m.desc, &["dk_voice_in"])
}

fn fx_view(sdk: &Sdk) -> Result<View> {
    let m = &sdk.fx;
    c_view("[fx.c]", &m.c, &m.fx_in, &m.desc, &["dk_fx_in"])
}

/// Everything that `render` reads from the tables of this part, checked once at the parse.
fn check_views(sdk: &Sdk) -> Result<()> {
    imports(sdk)?;
    machine_view(sdk)?;
    fx_view(sdk)?;
    Ok(())
}

/// The crate function a pure wrapper calls: the import name without `dk_` and a leading `module_ctx_`.
fn build_fn(name: &str) -> &str {
    let n = name.strip_prefix("dk_").unwrap_or(name);
    n.strip_prefix("module_ctx_").unwrap_or(n)
}

/// One `provided` import of a service as the data its `gen_exports.rs` is written from (`patchkit-gen` renders it).
#[derive(Clone, Debug)]
pub struct ExportRow {
    /// The import's name: the export's symbol.
    pub name: String,
    /// `Some(module)`: a hand-written function `crate::<module>::<name>`; `None`: a pure wrapper over `build::<build_fn>`.
    pub wrapper: Option<String>,
    /// A test-only import: in the export list, not type-checked against `api`.
    pub internal: bool,
    /// The parameters as Rust text: (name, type).
    pub args: Vec<(String, String)>,
    /// The result type as Rust text; `None` for `void`.
    pub ret: Option<String>,
    /// The crate function a pure wrapper calls.
    pub build_fn: String,
    /// The name of the `api::<Camel>Fn` type of the import.
    pub fn_type: String,
}

/// The exports of one service file with a `dks/` folder under `root`.
#[derive(Clone, Debug)]
pub struct ServiceExports {
    pub service: String,
    /// `services/<service>/dks`, relative to the repository root.
    pub dks: String,
    /// The rows, in the order of `sdk/decl`.
    pub rows: Vec<ExportRow>,
}

/// The version of each service that has a manifest (`[module] version`), by service name in the order of `sdk/decl`; test-only services left out.
pub fn service_versions(root: &std::path::Path) -> Result<Vec<(String, u32)>> {
    let decl = decl::Decl::read(root)?;
    let services = crate::service_catalogue::read(root)?;
    let text = with_generated_service_rows(&decl.text()?, &services)?;
    let sdk = with_services(parse(&text)?, &services)?;
    Ok(sdk
        .service
        .iter()
        .filter(|d| !d.test && d.version != 0)
        .map(|d| (d.name.clone(), d.version))
        .collect())
}

/// For every service with a `dks/` folder under `root` and `provided` imports, its exports. A service file with provided imports and no `dks/` folder is no file yet: it has none.
/// The list is `provided_exports`, test-only imports included: the header EXPORTS and `exports()` of a file are equal.
pub fn service_exports(root: &std::path::Path) -> Result<Vec<ServiceExports>> {
    let decl = decl::Decl::read(root)?;
    let services = crate::service_catalogue::read(root)?;
    let text = with_generated_service_rows(&decl.text()?, &services)?;
    let sdk = parse(&text)?;
    let imps = imports_checked(&sdk, true)?;
    let mut out = vec![];
    for d in sdk.service.iter() {
        let dks = format!("services/{}/dks", d.name);
        let mine: Vec<_> = imps
            .iter()
            .filter(|(im, _)| im.provided && im.service.as_deref() == Some(d.name.as_str()))
            .collect();
        if mine.is_empty() || !root.join(&dks).is_dir() {
            continue;
        }
        let rows = mine
            .iter()
            .map(|(im, sig)| ExportRow {
                name: im.name.clone(),
                wrapper: im.wrapper.clone(),
                internal: im.internal,
                args: sig
                    .iter()
                    .flat_map(|s| s.args.iter())
                    .map(|(t, n)| (rust_name(n), rust_ty(t)))
                    .collect(),
                ret: sig
                    .as_ref()
                    .filter(|s| !(s.ret.base == "void" && s.ret.ptr == 0))
                    .map(|s| rust_ty(&s.ret)),
                build_fn: build_fn(&im.name).to_string(),
                fn_type: format!("{}Fn", camel(&im.name)),
            })
            .collect();
        out.push(ServiceExports {
            service: d.name.clone(),
            dks,
            rows,
        });
    }
    Ok(out)
}

/// A struct of a typed view as C text.
fn c_struct(s: &mut String, name: &str, comment: &str, fields: &[CField]) {
    let _ = writeln!(s, "/** {comment} */\ntypedef struct {name} {{");
    for CField(t, n, doc) in fields {
        let d = format!("    {};", c_decl(t, n));
        let _ = writeln!(s, "{d:<39} /**< {doc} */");
    }
    let _ = writeln!(s, "}} {name};\n");
}

/// A typed C view header: `purpose` line, the include of the consts header, the two structs, the entry points.
fn view_h(
    guard: &str,
    file: &str,
    purpose: &str,
    consts_h: &str,
    structs: [(&str, &str, &[CField]); 2],
    fns: &[(String, Sig, String)],
    c: &CView,
    regs: &str,
) -> String {
    let mut s = format!("/**\n * @file {file}\n *\n * {purpose}");
    if let Some(t) = &c.intro {
        let _ = write!(s, "\n *\n * {}", t.trim());
    }
    let _ = writeln!(s, " */\n/* {HEADER} */");
    let _ = write!(
        s,
        "#ifndef {guard}\n#define {guard}\n\n#include <stdint.h>\n#include <{consts_h}>\n\n"
    );
    for (i, (name, comment, fields)) in structs.into_iter().enumerate() {
        let comment = match (&c.desc_doc, i) {
            (Some(d), 1) => d.trim(),
            _ => comment,
        };
        c_struct(&mut s, name, comment, fields);
    }
    let rules = match &c.rules {
        Some(t) => format!("{}\n{regs}", t.trim()),
        None => regs.trim_start().to_string(),
    };
    let _ = writeln!(s, "/* {rules} */\n");
    for (name, sig, doc) in fns {
        let _ = writeln!(s, "/** {doc} */");
        let _ = writeln!(
            s,
            "{};\n",
            c_decl(&sig.ret, &format!("{name}({})", c_args(sig)))
        );
    }
    let _ = writeln!(s, "#endif /* {guard} */");
    s
}

/// `sdk/include/dk/machines/gen/machine.h`: the structs and the entry points of the machine contract.
fn machine_h(sdk: &Sdk) -> Result<String> {
    let v = machine_view(sdk)?;
    Ok(view_h(
        "DK_GEN_MACHINE_H",
        "dk/machines/gen/machine.h",
        "The machine contract, version DK_MACHINE_V1, is the data and the entry points of a machine.",
        "dk/machines/gen/machine_consts.h",
        [
            (
                "dk_voice_in",
                "The input of one call of a machine.",
                &v.input,
            ),
            (
                "dk_machine_desc",
                "one per module in read-only data, found by the manifest's symbol",
                &v.desc,
            ),
        ],
        &v.fns,
        &sdk.machine.c,
        &register_comment(sdk),
    ))
}

/// `sdk/include/dk/fx/gen/fx.h`: the structs and the entry point of the FX contract.
fn fx_h(sdk: &Sdk) -> Result<String> {
    let v = fx_view(sdk)?;
    Ok(view_h(
        "DK_GEN_FX_H",
        "dk/fx/gen/fx.h",
        "The effect contract, version DK_FX_V1, is the data and the entry point of an effect.",
        "dk/fx/gen/fx_consts.h",
        [
            ("dk_fx_in", "The input of one call of an effect.", &v.input),
            ("dk_fx_desc", "one per module in read-only data", &v.desc),
        ],
        &v.fns,
        &sdk.fx.c,
        &register_comment(sdk),
    ))
}

/// One name, range (`R0-R15`) or group (`MR`) of `[dsp.registers]` as register names.
fn expand_register(spec: &str) -> std::result::Result<Vec<String>, String> {
    if let Some((_, names)) = REG_GROUPS.iter().find(|(g, _)| *g == spec) {
        return Ok(names.iter().map(|n| n.to_string()).collect());
    }
    let Some((lo, hi)) = spec.split_once('-') else {
        return Ok(vec![spec.to_string()]);
    };
    let at = lo.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (prefix, from, to) = (
        &lo[..at],
        lo[at..].parse::<u32>(),
        hi.strip_prefix(&lo[..at]).unwrap_or(hi).parse::<u32>(),
    );
    match (from, to) {
        (Ok(a), Ok(b)) if !prefix.is_empty() && a <= b => {
            Ok((a..=b).map(|n| format!("{prefix}{n}")).collect())
        }
        _ => Err(format!("bad register range {spec:?}")),
    }
}

/// The register names of a list of `[dsp.registers]` entries, in order. The one expansion of ranges and groups: every name must be one
/// that `dksharc::defuse::reg_name` prints, and none may appear twice.
fn expand_registers(what: &str, specs: &[String]) -> Result<Vec<String>> {
    let known: std::collections::BTreeSet<String> = (0..dksharc::defuse_table::NUREG
        + dksharc::defuse_table::SPECIAL_NAMES.len())
        .map(|c| dksharc::defuse::reg_name(c as u8))
        .collect();
    let mut out: Vec<String> = vec![];
    for spec in specs {
        let names =
            expand_register(spec).map_err(|e| err!("{SOURCE}: [dsp.registers] {what}: {e}"))?;
        for n in names {
            if !known.contains(&n) {
                return Err(err!(
                    "{SOURCE}: [dsp.registers] {what}: {n} is not a register name of dksharc"
                ));
            }
            if out.contains(&n) {
                return Err(err!("{SOURCE}: [dsp.registers] {what}: {n} twice"));
            }
            out.push(n);
        }
    }
    Ok(out)
}

/// `[dsp.registers]` checked once at the parse: known names, no register in two classes, the entry address register in `clobber` and the
/// return address register in no class (it is keep by the entry convention).
fn registers_checked(sdk: &Sdk) -> Result<()> {
    let r = &sdk.dsp.registers;
    let mut seen: Vec<(&str, Vec<String>)> = vec![];
    for (name, _, specs) in r.classes() {
        let names = expand_registers(name, specs)?;
        for (other, o) in &seen {
            if let Some(n) = names.iter().find(|n| o.contains(n)) {
                return Err(err!(
                    "{SOURCE}: [dsp.registers] {n} is in {other} and in {name}"
                ));
            }
        }
        seen.push((name, names));
    }
    let entry = expand_registers("entry", std::slice::from_ref(&r.entry.entry))?;
    let ret = expand_registers("entry", std::slice::from_ref(&r.entry.ret))?;
    if let Some(n) = entry
        .iter()
        .find(|n| !seen.iter().any(|(c, v)| *c == "clobber" && v.contains(n)))
    {
        return Err(err!(
            "{SOURCE}: [dsp.registers] {n} is the entry address register and not in clobber"
        ));
    }
    if let Some(n) = ret.iter().find(|n| seen.iter().any(|(_, v)| v.contains(n))) {
        return Err(err!(
            "{SOURCE}: [dsp.registers] {n} is the return address register and in a class"
        ));
    }
    Ok(())
}

/// The register rules as lines of the block comment of the generated C views, one line per class.
fn register_comment(sdk: &Sdk) -> String {
    let r = &sdk.dsp.registers;
    let mut s = String::from("   Registers (the table is sdk/dsp/REGISTERS.md):");
    for (name, rule, specs) in r.classes() {
        let _ = write!(s, "\n   {name} ({rule}): {}", specs.join(", "));
    }
    let _ = write!(
        s,
        "\n   entry: {} is the entry address (it may be overwritten), {} the return address (keep).",
        r.entry.entry, r.entry.ret
    );
    s
}

/// `packages/dksharc/src/rules_table.rs`: the classes as expanded register names.
fn rules_rs(sdk: &Sdk) -> Result<String> {
    let r = &sdk.dsp.registers;
    let mut s = String::from(
        "//! Generated by `patchkit gen` from sdk/sdk.toml ([dsp.registers]). Do not edit.\n//! The register classes of the DSP contract (sdk/dsp/REGISTERS.md) as the names `defuse::reg_name` prints.\n",
    );
    for (name, rule, specs) in r.classes() {
        let list = expand_registers(name, specs)?
            .iter()
            .map(|n| format!("{n:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = write!(
            s,
            "\n/// {name}: {rule}.\npub const {}: &[&str] = &[{list}];\n",
            name.to_uppercase()
        );
    }
    let _ = write!(
        s,
        "\n/// The register that holds the entry address (it is in clobber).\npub const ENTRY: &str = {:?};\n\n/// The register that holds the return address (it is keep).\npub const RETURN: &str = {:?};\n",
        r.entry.entry, r.entry.ret
    );
    Ok(s)
}

/// `sdk/dsp/REGISTERS.md`: the table of the register contract.
fn registers_md(sdk: &Sdk) -> String {
    let r = &sdk.dsp.registers;
    let mut s = format!(
        "<!-- {HEADER} -->\n\n# DSP register contract\n\n\
         The one register contract for module DSP code, on both devices. The table is `[dsp.registers]` in `sdk/sdk.toml`.\n\
         `patchkit gen` writes this file, the rule comments of `sdk/include/dk/machines/gen/machine.h` and `fx.h`, and `packages/dksharc/src/rules_table.rs`.\n\
         The check in `dksharc::rules` runs in `patchkit build` for module code. It only warns for now.\n\n\
         | Class | Registers | Rule |\n| --- | --- | --- |\n"
    );
    for (name, rule, specs) in r.classes() {
        let _ = writeln!(s, "| {name} | `{}` | {rule} |", specs.join(", "));
    }
    let _ = write!(
        s,
        "\n## Entry\n\nThe adapter enters a module function with `{e}` = the entry address and `{t}` = the return address, and the module returns with `JUMP (M13, {t})`. `{e}` may be overwritten (both adapters restore it); `{t}` is treated as keep.\n\n\
         ## Why never_write\n\nThe stock interrupt code reads {list} at any instruction. A save before the write and a restore after it do not help: an interrupt between the two reads the changed value. So a module does not write these registers at all.\n\n\
         ## Names\n\nA range such as `R0-R15` stands for the registers one by one. A group stands for the registers that `dksharc` names separately: `MR` is MRF, MRB, MSF and MSB; `ASTAT` is ASTATX and ASTATY; `STKY` is STKYX and STKYY; `LCNTR` is LCNTR, CURLCNTR and LADDR (the loop registers).\n",
        e = r.entry.entry,
        t = r.entry.ret,
        list = r.never_write.join(", ")
    );
    s
}

/// `sdk/include/dk/shared/log_kinds.h`: the log kinds as `DK_LOG_<NAME>` numbers for `dk_log_event`.
fn log_kinds_h(sdk: &Sdk) -> String {
    let mut s = format!(
        "/**\n * @file dk/shared/log_kinds.h\n *\n * The log kinds are the numbers of the log events of the runtime, for `dk_log_event`. */\n/* {HEADER} */\n#ifndef DK_GEN_LOG_KINDS_H\n#define DK_GEN_LOG_KINDS_H\n\n"
    );
    let _ = writeln!(
        s,
        "/** A flag of `dk_log_event`: the event is an error; the log keeps it also when debug is off. */\n#define DK_LOG_F_ERROR {}\n/** A flag of `dk_log_event`: the log keeps the event also when debug is off. */\n#define DK_LOG_F_KEEP {}\n",
        sdk.log.f_error, sdk.log.f_keep
    );
    s.push_str("enum {\n");
    for k in &sdk.log.kind {
        let _ = writeln!(s, "    DK_LOG_{} = {},", k.name, k.id);
    }
    s.push_str("};\n");
    s.push_str("\n#endif /* DK_GEN_LOG_KINDS_H */\n");
    s
}

/// Whether the service `name` is a test service (`[[service]] test = true`).
fn is_test_service(sdk: &Sdk, name: &str) -> bool {
    sdk.service.iter().any(|d| d.name == name && d.test)
}

/// The three `#define` lines of the kind `n`: the owning service, the local number and the record length.
fn record_defines(s: &mut String, n: &str, k: &RecKind) {
    let _ = writeln!(
        s,
        "#define DK_RECORD_SERVICE_{n} 0x{:08x}u /**< the service that owns the kind */",
        dkheader::name_hash(&k.service)
    );
    let _ = writeln!(
        s,
        "#define DK_RECORD_KIND_{n} {} /**< the number of the kind in its service */{}",
        k.id,
        if k.generic {
            ""
        } else {
            " /* not generic: a builder writes it */"
        }
    );
    let _ = writeln!(
        s,
        "#define DK_RECORD_LEN_{n} {} /**< with the 8-byte record header */",
        k.len
    );
}

/// `sdk/include/dk/shared/records.h`: the record kinds (`[[service.record]]`) for `dk_record_add`.
fn records_h(sdk: &Sdk) -> String {
    let mut s = format!(
        "/**\n * @file dk/shared/records.h\n *\n * The record kinds are what a module can declare, such as an LFO shape.\n\n   For a generic kind, call its `dk_<kind>_add` function. It gives the service and the kind to `dk_record_add`. */\n/* {HEADER} */\n#ifndef DK_GEN_RECORDS_H\n#define DK_GEN_RECORDS_H\n\n#include <stdint.h>\n#include <dk/shared/imports.h>\n\n"
    );
    // the public header lists the kinds of the services of the SDK; the kinds of a test service are not in it (a test module gets the constants of its records in its own `build/gen/module_ids.h`)
    let mut kinds: Vec<_> = sdk
        .records
        .kinds
        .iter()
        .filter(|(_, k)| !is_test_service(sdk, &k.service))
        .collect();
    kinds.sort_by(|a, b| (&a.1.service, a.1.id).cmp(&(&b.1.service, b.1.id)));
    for (n, k) in &kinds {
        record_defines(&mut s, n, k);
    }
    // the typed call of a generic kind: the service and the kind are the call's, not the module's
    for (n, k) in kinds.iter().filter(|(_, k)| k.generic) {
        let _ = write!(
            s,
            "\n/** Declares one `{lower}` record. Call it in `init`. `bytes` is the record without its 8-byte header, and `len` is {body}.\n * Returns 0, DK_E_CONTEXT, DK_E_FORMAT or DK_E_DECL_FULL. */\nstatic inline int32_t dk_{lower}_add(dk_module_ctx *ctx, const void *bytes, uint32_t len)\n{{\n    return dk_record_add(ctx, DK_RECORD_SERVICE_{n}, DK_RECORD_KIND_{n}, bytes, len);\n}}\n",
            lower = n.to_lowercase(),
            body = k.len - 8
        );
    }
    s.push_str("\n#endif /* DK_GEN_RECORDS_H */\n");
    s
}

/// `sdk/include/dk/page/gen/page_consts.h`: the constants of `[page] consts`.
fn page_consts_h(sdk: &Sdk) -> String {
    let mut s = format!(
        "/**\n * @file dk/page/gen/page_consts.h\n *\n * These constants are the row templates of a parameter, the display of an effect parameter and the routes of an effect. */\n/* {HEADER} */\n#ifndef DK_GEN_PAGE_CONSTS_H\n#define DK_GEN_PAGE_CONSTS_H\n\n"
    );
    for c in &sdk.page.consts {
        if let Some(d) = &c.doc {
            let _ = writeln!(s, "/** {d} */");
        }
        let _ = writeln!(s, "#define {} {}", c.name, c.value);
    }
    s.push_str("\n#endif /* DK_GEN_PAGE_CONSTS_H */\n");
    s
}

/// `sdk/include/dk/ui/gen/knob_box.h`: the constants of `[knob_box] consts`, as an enum (no macro; a value is a name, not an address).
fn knob_box_h(sdk: &Sdk) -> String {
    let mut s = format!(
        "/**\n * @file dk/ui/gen/knob_box.h\n *\n * The knob box is the place of the firmware knob in a parameter cell. */\n/* {HEADER} */\n#ifndef DK_GEN_KNOB_BOX_H\n#define DK_GEN_KNOB_BOX_H\n\nenum {{\n"
    );
    let last = sdk.knob_box.consts.len().saturating_sub(1);
    for (i, c) in sdk.knob_box.consts.iter().enumerate() {
        if let Some(d) = &c.doc {
            let _ = writeln!(s, "    /** {d} */");
        }
        let comma = if i == last { "" } else { "," };
        let _ = writeln!(s, "    {} = {}{comma}", c.name, c.value);
    }
    s.push_str("};\n\n#endif /* DK_GEN_KNOB_BOX_H */\n");
    s
}

/// `sdk/include/dk/ui/gen/focus_consts.h`: the numbers of `[focus]`, as enums with the names of the public API.
fn focus_consts_h(sdk: &Sdk) -> String {
    let mut s = format!(
        "/**\n * @file dk/ui/gen/focus_consts.h\n *\n * These are the numbers of `dk_focus`. Include <dk/ui/controls/focus.h>, not this file. */\n/* {HEADER} */\n#ifndef DK_GEN_FOCUS_CONSTS_H\n#define DK_GEN_FOCUS_CONSTS_H\n"
    );
    let f = &sdk.focus;
    for c in f.consts.iter().filter(|c| c.host_override) {
        let _ = writeln!(
            s,
            "\n{}\n#ifndef {name}\n#define {name} {}\n#endif",
            c_doc("", &c.doc),
            c.value,
            name = c.name
        );
    }
    for (doc, tag, consts) in [
        (
            "The limits and special values of the focus.",
            None,
            &f.consts,
        ),
        (
            "The kind of a component, and so of the action that it reports.",
            Some("dk_component_kind"),
            &f.kinds,
        ),
        (
            "The action that a component reports, in `dk_route.action`. The values are in `arg0` and `arg1`.",
            Some("dk_focus_action"),
            &f.actions,
        ),
    ] {
        let open = tag.map_or("enum".to_string(), |t| format!("typedef enum {t}"));
        let _ = writeln!(s, "\n{}\n{open} {{", c_doc("", doc));
        for c in consts.iter().filter(|c| !c.host_override) {
            let value = if c.value >= 0x100 {
                format!("0x{:x}", c.value)
            } else {
                c.value.to_string()
            };
            let _ = writeln!(s, "{}\n    {} = {value},", c_doc("    ", &c.doc), c.name);
        }
        let _ = match tag {
            Some(t) => writeln!(s, "}} {t};"),
            None => writeln!(s, "}};"),
        };
    }
    s.push_str("\n#endif /* DK_GEN_FOCUS_CONSTS_H */\n");
    s
}

/// `sdk/include/dk/input/gen/input_consts.h`: the constants of `[input] consts`, as unsigned values (a bit 31 stays an `unsigned`).
fn input_consts_h(sdk: &Sdk) -> String {
    let mut s = format!(
        "/**\n * @file dk/input/gen/input_consts.h\n *\n * These are the constants of input events and module screens (<dk/platform/input_event.h>, <dk/platform/ui.h>). */\n/* {HEADER} */\n#ifndef DK_GEN_INPUT_CONSTS_H\n#define DK_GEN_INPUT_CONSTS_H\n\n"
    );
    for c in &sdk.input.consts {
        if let Some(d) = &c.doc {
            let _ = writeln!(s, "/** {d} */");
        }
        if c.value < 0x8000 {
            let _ = writeln!(s, "#define {} {}u", c.name, c.value);
        } else {
            let _ = writeln!(s, "#define {} {:#x}u", c.name, c.value);
        }
    }
    s.push_str("\n#endif /* DK_GEN_INPUT_CONSTS_H */\n");
    s
}

/// The folder of `sdk/decl/` that holds one file for each service.
const SERVICES_DIR: &str = "services";

/// The file of the `[[service]]` row of a service with a manifest, written by `patchkit gen` (relative to `sdk/decl/`).
fn service_file(name: &str) -> String {
    format!("{SERVICES_DIR}/{name}.toml")
}

/// The `[[service]]` row of a service with a manifest: its file in `sdk/decl/services/`.
fn service_row(f: &crate::service_catalogue::ServiceFile) -> String {
    let mut row = format!(
        "# Written by `patchkit gen` from the manifest of the service ({}); do not edit.\n[[service]]\nname = {:?}\n",
        f.path, f.service
    );
    if f.decl.test {
        row.push_str("test = true\n");
    }
    row
}

/// `text` (the whole contract) with the `[[service]]` rows in callback order: one generated row for each service manifest (the folder's files of them are replaced, whatever order
/// the loader read them in), then the hand-written rows of the services that have no manifest (a test service of the SDK imports), in the order they were read.
fn with_generated_service_rows(
    text: &str,
    services: &[crate::service_catalogue::ServiceFile],
) -> Result<String> {
    let mut out = String::new();
    let mut hand = String::new();
    for c in chunks(text) {
        if c.top() != "service" {
            out.push_str(&c.text);
        } else if !services
            .iter()
            .any(|f| Some(f.service.as_str()) == c.name())
        {
            hand.push_str(&c.text);
        }
    }
    let mut order: Vec<&crate::service_catalogue::ServiceFile> = services.iter().collect();
    order.sort_by_key(|f| (f.callback_order, f.service.as_str()));
    for f in order {
        out.push_str(&service_row(f));
        out.push('\n');
    }
    out.push_str(&hand);
    Ok(out)
}

/// The outputs from the text of the contract (`Decl::text`): (path relative to the repository root, text). The generated `[[service]]` rows are not among them: `generate` writes each into its file of `sdk/decl/services/`.
pub fn render(
    text: &str,
    services: &[crate::service_catalogue::ServiceFile],
) -> Result<Vec<(String, String)>> {
    let text = &with_generated_service_rows(text, services)?;
    let sdk = with_services(parse(text)?, services)?;
    check_identity(&sdk)?;
    let mut out = vec![
        (PY_OUT.to_string(), python(&sdk)?),
        (INC_OUT.to_string(), machine_inc(&sdk)),
        (FX_INC_OUT.to_string(), fx_inc(&sdk)),
        (C_MACHINE_OUT.to_string(), machine_consts_h(&sdk)),
        (C_FX_OUT.to_string(), fx_consts_h(&sdk)),
        (C_LIMITS_OUT.to_string(), limits_h(&sdk)),
        (C_MODULE_WORDS_OUT.to_string(), module_words_h(&sdk)),
        (TS_MODULE_WORDS_OUT.to_string(), ts_module_words(&sdk)),
        (C_STATUS_OUT.to_string(), status_h(&sdk)),
        (C_SAMPLE_OUT.to_string(), sample_h(&sdk)?),
        (SAMPLE_INC_OUT.to_string(), sample_inc(&sdk)?),
        (STUB_INC_OUT.to_string(), stub_inc(&sdk)?),
        (IMAGE_SLOTS_OUT.to_string(), image_slots_inc(&sdk)),
        (REPLY_INC_OUT.to_string(), sdk.dsp.reply.inc(HEADER)?),
        (REPLY_C_OUT.to_string(), sdk.dsp.reply.c_header(HEADER)?),
        (REPLY_RS_OUT.to_string(), sdk.dsp.reply.rust(HEADER)?),
        (REPLY_TS_OUT.to_string(), sdk.dsp.reply.typescript(HEADER)?),
        (REPLY_JSON_OUT.to_string(), sdk.dsp.reply.json()?),
        (BULK_RS_OUT.to_string(), rust_bulk(&sdk)),
        (BULK_TS_OUT.to_string(), ts_bulk(&sdk)),
        (LIMITS_RS_OUT.to_string(), rust_limits(&sdk)),
        (SERVICES_RS_OUT.to_string(), rust_services(&sdk)),
        (C_MACHINE_VIEW_OUT.to_string(), machine_h(&sdk)?),
        (C_FX_VIEW_OUT.to_string(), fx_h(&sdk)?),
        (C_KNOB_BOX_OUT.to_string(), knob_box_h(&sdk)),
        (C_FOCUS_CONSTS_OUT.to_string(), focus_consts_h(&sdk)),
        (C_PAGE_CONSTS_OUT.to_string(), page_consts_h(&sdk)),
        (C_INPUT_CONSTS_OUT.to_string(), input_consts_h(&sdk)),
        (C_RECORDS_OUT.to_string(), records_h(&sdk)),
        (C_LOG_KINDS_OUT.to_string(), log_kinds_h(&sdk)),
        (RULES_RS_OUT.to_string(), rules_rs(&sdk)?),
        (REGISTERS_MD_OUT.to_string(), registers_md(&sdk)),
    ];
    out.extend(gen_sdk::files(&sdk)?);
    out.extend(c_imports::files(&sdk)?);
    out.extend(proto::files(&sdk));
    Ok(out)
}

/// (constant name, value, doc) of one `IDENTITY` enum value.
pub(crate) type IdentityRow = (String, u8, String);

/// What the runtime's ABI spec (`abigen`) takes from `sdk/decl`: the load result codes, the CAPACITY kinds and the module limit (`modules`).
pub(crate) struct AbiInputs {
    /// (name, code, text) from -1 down.
    pub(crate) codes: Vec<(String, i32, String)>,
    /// (name, limit kind number, label, title) of the `[[core_pool]]`s in file order.
    pub(crate) core_pools: Vec<(String, u8, Option<String>, String)>,
    /// (name, owner hash, pool name hash) of the `[records.resources]`: the pools a module's claims name.
    pub(crate) uses_pools: Vec<(String, u32, u32)>,
    /// (name, code, text) of `[load.state]` in code order.
    pub(crate) states: Vec<(String, u8, String)>,
    /// `[limits.max] modules`: the boot rows and the module record ceiling.
    pub(crate) modules: u64,
    /// `[limits.format] sel_v1_paths`: the paths of the selection's head record.
    pub(crate) sel_v1_paths: u64,
    /// `[limits.max] selection_paths`: the paths a saved selection holds in all (`SEL_CEIL`).
    pub(crate) selection_paths: u64,
    pub(crate) provider_max: u64,
    /// (constant name, value, doc) of `[[limits.format.module_type]]`.
    pub(crate) module_types: Vec<IdentityRow>,
    /// (constant name, value, doc) of `[[limits.format.module_category]]`.
    pub(crate) module_categories: Vec<IdentityRow>,
}

fn identity_rows(list: &[IdentityName]) -> Vec<IdentityRow> {
    list.iter()
        .map(|v| (identity_const(&v.name), v.value, v.doc.clone()))
        .collect()
}

/// `AbiInputs` of a `sdk/decl` text.
pub(crate) fn abi_inputs(text: &str) -> Result<AbiInputs> {
    let sdk = parse(text)?;
    Ok(AbiInputs {
        codes: by_code(&sdk.load.status)
            .into_iter()
            .map(|(n, s)| (n.clone(), s.code, s.text.clone()))
            .collect(),
        core_pools: sdk
            .core_pool
            .iter()
            .map(|c| {
                (
                    c.name.clone(),
                    limit_kind_number(&c.limit_kind),
                    c.label.clone(),
                    c.title.clone(),
                )
            })
            .collect(),
        uses_pools: sdk
            .records
            .resources
            .iter()
            .map(|(n, r)| {
                (
                    n.clone(),
                    dkheader::name_hash(&r.owner),
                    dkheader::name_hash(&r.pool),
                )
            })
            .collect(),
        states: {
            let mut v: Vec<_> = sdk
                .load
                .state
                .iter()
                .map(|(n, s)| (n.clone(), s.code, s.text.clone()))
                .collect();
            v.sort_by_key(|x| x.1);
            v
        },
        modules: sdk.limits.max.modules,
        sel_v1_paths: sdk.limits.format.sel_v1_paths as u64,
        selection_paths: sdk.limits.max.selection_paths,
        provider_max: sdk.limits.format.provider_max as u64,
        module_types: identity_rows(&sdk.limits.format.module_type),
        module_categories: identity_rows(&sdk.limits.format.module_category),
    })
}

/// The files of `dkrt-abi` that a service file and the runtime share across the boundary (interfaces B and C), relative to the repository root. `gen_svc_abi.rs`
/// itself and the other files of the crate are not in the list.
pub const SVC_ABI_FILES: [&str; 14] = [
    "runtime/core/abi/src/service.rs",
    "runtime/core/abi/src/core_api.rs",
    // the rows `CoreApi` copies out to a service
    "runtime/core/abi/src/binding.rs",
    // the entries of a module's declaration, which `CoreApi` copies out too
    "runtime/core/abi/src/declared.rs",
    "runtime/core/abi/src/link.rs",
    "runtime/core/abi/src/dsp.rs",
    "runtime/core/abi/src/registry.rs",
    "runtime/core/abi/src/core_imports.rs",
    CORE_TABLES_OUT,
    "runtime/core/abi/src/platform.rs",
    // the owner and scope codes of the settings imports, and the reserved owners the runtime knows
    "runtime/core/abi/src/settings_owner.rs",
    "runtime/core/abi/src/settings_scope.rs",
    "runtime/core/abi/src/settings_reply.rs",
    // the slot offsets of the hook stubs: the image stubs and the dispatch code of a service must agree on them
    STUB_INC_OUT,
];

/// FNV-1a (32 bits) over each file as its name, a zero byte, its bytes and a zero byte, in the given order. Never 0 (0 means "no interface B or C" in the
/// header word).
pub fn svc_abi_hash(files: &[(&str, &[u8])]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    let mut eat = |b: u8| {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    };
    for (name, bytes) in files {
        name.bytes().for_each(&mut eat);
        eat(0);
        bytes.iter().copied().for_each(&mut eat);
        eat(0);
    }
    if h == 0 { 1 } else { h }
}

/// `runtime/core/abi/src/gen_svc_abi.rs`: the hash of `SVC_ABI_FILES` as read under `root`. `dkrt-abi` mixes the sizes of the shared structs into it.
fn svc_abi_rs(root: &std::path::Path, generated: &[(&str, &str)]) -> Result<String> {
    let mut bytes = vec![];
    for rel in SVC_ABI_FILES {
        // a boundary file that `patchkit gen` writes itself is hashed as it is written now, not as it lies on disk from the last run
        if let Some((_, text)) = generated.iter().find(|(path, _)| *path == rel) {
            bytes.push(text.as_bytes().to_vec());
            continue;
        }
        let path = root.join(rel);
        bytes.push(std::fs::read(&path).map_err(|e| err!("{}: {e}", path.display()))?);
    }
    // The labels are part of the on-device ABI hash and predate the repository move.
    let labels = SVC_ABI_FILES.map(|path| {
        path.strip_prefix("runtime/core/").map_or_else(
            || path.to_string(),
            |suffix| format!("modules/core/runtime/{suffix}"),
        )
    });
    let files: Vec<_> = labels
        .iter()
        .zip(&bytes)
        .map(|(label, bytes)| (label.as_str(), bytes.as_slice()))
        .collect();
    Ok(format!(
        "// {HEADER}\n\n/// The hash of the boundary files of this crate (`patchkit::sdkgen::SVC_ABI_FILES`); `SVC_ABI` mixes the sizes of the shared structs into it.\npub const FILES_HASH: u32 = {:#010x};\n",
        svc_abi_hash(&files)
    ))
}

/// `runtime/core/abi/src/gen_core_tables.rs`: `core_table_imports!`, the platform-table verbs as the tail of the `core_imports!` list. `core_imports!` hands its own list to it, and it
/// invokes the consumer macro with that list and the verbs (`[[core_table]]` of `sdk/decl`, in order).
fn core_tables_rs(sdk: &Sdk) -> String {
    let mut s = format!(
        "// {HEADER}\n\n/// Invoke `$m! {{ <the imports given> <the platform-table verbs> }}`: the list of `core_imports!` with the `dkc_table*` verbs of `sdk/sdk.toml` `[[core_table]]` behind it.\n#[macro_export]\nmacro_rules! core_table_imports {{\n    ($m:ident, {{ $($rest:tt)* }}) => {{\n        $m! {{\n            $($rest)*\n            // ---- appended: the platform tables (`CoreApi::table*`): a handle or a negative status; `row` is `len` bytes\n"
    );
    for v in &sdk.core_table {
        let _ = writeln!(s, "            // {}", v.doc);
        let _ = writeln!(s, "            fn {}({}) -> {};", v.name, v.args, v.ret);
    }
    s.push_str("        }\n    };\n}\n");
    s
}

/// The catalogue (`sdk/gen/catalogue.json`, `packages/workbench-core/src/gen_resources.ts`): the core pools of the CAPACITY kinds, the services' pools and records, the
/// profile of each device and the platform tables the platform modules declare (`[[table]]` of `runtime/platform/*/module.toml`, none until one does).
fn catalogue_files(
    sdk: &Sdk,
    services: &[crate::service_catalogue::ServiceFile],
    root: &std::path::Path,
) -> Result<Vec<(String, String)>> {
    use crate::catalogue::{CorePool, PlatformTable, Sources};
    let core = sdk
        .core_pool
        .iter()
        .map(|c| CorePool {
            pool: format!("core.{}", c.name),
            title: c.title.clone(),
            label: c.label.clone(),
            limit_kind: c.limit_kind.clone(),
            unit: c.unit.clone(),
        })
        .collect();
    let devices = crate::devdata::profile_values()
        .into_iter()
        .map(|(short, keys)| {
            let id = keys
                .iter()
                .find(|(k, _)| k == "id")
                .map_or(0, |(_, v)| *v as u32);
            (short, id, keys)
        })
        .collect();
    let platform = crate::resource::PlatformTables::read(root)?;
    let tables = platform
        .docs()
        .iter()
        .map(|t| {
            Ok(PlatformTable {
                module: t.module().to_string(),
                fields: serde_json::to_value(t.fields())
                    .map_err(|e| err!("{}: {e}", t.module()))?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let runtime = crate::service_catalogue::runtime_devices();
    let image_tables = platform.image_tables(&runtime, &crate::service_catalogue::is_number)?;
    let doc = crate::catalogue::build(&Sources {
        devices,
        tables,
        services,
        core,
    })?;
    let mut files = vec![crate::resource::image_tables_file(&image_tables)];
    files.extend(service_constants(services)?);
    files.extend([
        (
            crate::catalogue::JSON_OUT.to_string(),
            crate::catalogue::json_text(&doc),
        ),
        (
            crate::catalogue::TS_OUT.to_string(),
            crate::catalogue::ts_text(&doc),
        ),
    ]);
    Ok(files)
}

/// `src/gen_resources.rs` of every service of the repository that declares a resource (`resource::constants`).
fn service_constants(
    services: &[crate::service_catalogue::ServiceFile],
) -> Result<Vec<(String, String)>> {
    let mut files = vec![];
    for f in services
        .iter()
        .filter(|f| !f.decl.test && !f.decl.resource.is_empty())
    {
        let mut devices = vec![];
        for short in &f.targets {
            let numbers = crate::resource::DeviceLimits::of(short)?;
            devices.push((numbers.get("id")? as u32, numbers));
        }
        devices.sort_by_key(|(id, _)| *id);
        devices.dedup_by_key(|(id, _)| *id);
        let Some(crate_dir) = f.path.strip_suffix("dks/module.toml") else {
            return Err(err!(
                "{}: a service manifest is `<crate>/dks/module.toml`",
                f.path
            ));
        };
        files.push((
            format!("{crate_dir}src/gen_resources.rs"),
            crate::resource::constants::render(&f.service, &f.decl.resource, &devices),
        ));
    }
    Ok(files)
}

/// The outputs, reading `sdk/decl` and the runtime's `abi.toml` under the repository root.
pub fn generate(root: &std::path::Path) -> Result<Vec<(String, String)>> {
    let decl = decl::Decl::read(root)?;
    // an optional import is a change of the resident table's layout: never recorded without the author knowing it
    if let Some(name) = decl.unrecorded_optional()?.first() {
        return Err(err!(
            "{}/{}: the optional import {name} has no place. An optional call changes the layout of the resident table: raise RESIDENT_MAJOR (runtime/core/abi/src/resident/table.rs), which needs a flash, then add the name at the end of the list (sdk/README.md \"Add a call\")",
            decl::DIR,
            decl::IMPORT_ORDER
        ));
    }
    let text = decl.text()?;
    let services = crate::service_catalogue::read(root)?;
    let text = with_generated_service_rows(&text, &services)?;
    let mut files = render(&text, &services)?;
    for f in &services {
        files.push((
            format!("{SOURCE}/{}", service_file(&f.service)),
            service_row(f),
        ));
    }
    let abi_path = root.join(crate::abigen::SOURCE);
    let abi =
        std::fs::read_to_string(&abi_path).map_err(|e| err!("{}: {e}", abi_path.display()))?;
    files.extend(crate::abigen::render(&abi, &abi_inputs(&text)?)?);
    files.push(import_table::file(&parse(&text)?)?);
    let core_tables = core_tables_rs(&parse(&text)?);
    files.push((
        SVC_ABI_OUT.to_string(),
        svc_abi_rs(root, &[(CORE_TABLES_OUT, &core_tables)])?,
    ));
    files.push((CORE_TABLES_OUT.to_string(), core_tables));
    files.extend(catalogue_files(
        &with_services(parse(&text)?, &services)?,
        &services,
        root,
    )?);
    files.extend(crate::service_registry::generate(root, &services)?);
    Ok(files)
}

/// The number of a `limit_kind` name (`dkheader::limit_kind`).
fn limit_kind_number(name: &str) -> u8 {
    match name {
        "format" => dkheader::limit_kind::FORMAT,
        "physical" => dkheader::limit_kind::PHYSICAL,
        "slots" => dkheader::limit_kind::SLOTS,
        "internal" => dkheader::limit_kind::INTERNAL,
        _ => dkheader::limit_kind::BUDGET,
    }
}
