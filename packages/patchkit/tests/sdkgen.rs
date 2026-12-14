//! The module contract: the files `patchkit gen` writes from `sdk/decl` are current (a stale one fails here as it fails
//! `patchkit gen --check`).

use patchkit::sdkgen;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The contract of `sdk/decl/` as one document.
fn sdk_text() -> String {
    sdkgen::decl::Decl::read(&root()).unwrap().text().unwrap()
}

/// The outputs of `text` (a changed contract text (`sdk/decl`)) with the record kinds of the service manifests of the repository.
fn render(text: &str) -> patchkit::error::Result<Vec<(String, String)>> {
    sdkgen::render(text, &patchkit::service_catalogue::read(&root())?)
}

#[test]
fn a_bad_type_or_view_is_refused() {
    let text = sdk_text();
    // an import signature with a type the contract does not know
    let bad = text.replacen(
        "i32 (dk_module_ctx *ctx, dk_settings **out)",
        "i32 (dk_module_ctx *ctx, u64 *out)",
        1,
    );
    assert_ne!(bad, text);
    assert!(render(&bad).unwrap_err().0.contains("unknown type"));
    // the names of a typed C view are the contract's name list, in order
    let broken = text.replace("\"i32 pitch // ", "\"i32 pitchx // ");
    assert_ne!(broken, text);
    assert!(render(&broken).unwrap_err().0.contains("name list"));
}

#[test]
fn bad_protocol_ranges_commands_and_core_pools_are_refused() {
    let text = sdk_text();
    // a command range a module may register that overlaps a command or leaves the 6-bit numbers is refused
    for bad in [
        "remote = [0x38, 0x40]",
        "remote = [0x10, 0x18]",
        "remote = [0x3f, 0x38]",
        "remote = [0, 0x08]",
        "remote = [0x38, 0x3e]",
    ] {
        let broken = text.replace("remote = [0x38, 0x3d]", bad);
        assert_ne!(broken, text);
        assert!(render(&broken).is_err(), "{bad}");
    }
    // a command of a service module outside every range is refused
    let broken = text.replace("REMOTE_KEY = 0x38 ", "REMOTE_KEY = 0x10 ");
    assert_ne!(broken, text);
    assert!(render(&broken).is_err());
    // two core pools with one name, or a limit kind that is none of the four, are refused
    let dup = text.replace(
        "name = \"stage\"\nlimit_kind",
        "name = \"arena\"\nlimit_kind",
    );
    assert_ne!(dup, text);
    assert!(render(&dup).unwrap_err().0.contains("core pool"));
    let kind = text.replace(
        "limit_kind = \"physical\"\nunit = \"instructions\"\nlabel = \"LOAD\"",
        "limit_kind = \"big\"\nunit = \"instructions\"\nlabel = \"LOAD\"",
    );
    assert_ne!(kind, text);
    assert!(render(&kind).unwrap_err().0.contains("limit_kind"));
}

/// The text of the generated files below `dir`, in path order.
fn under(files: &[(String, String)], dir: &str) -> String {
    let mut v: Vec<_> = files.iter().filter(|f| f.0.starts_with(dir)).collect();
    v.sort();
    v.iter().map(|f| f.1.as_str()).collect()
}

#[test]
fn imports_of_other_modules_get_stubs_from_absent() {
    let text = sdk_text();
    let files = render(&text).unwrap();
    let rs = &under(&files, "runtime/core/sdk/src/gen_sdk/");
    // the ui calls are linked by name and have a failure value as a stub; the table lists the address the resident table's row gives and the stub's
    assert!(rs.contains("pub fn dk_ui_toast(ui: *mut u8, text: *const u8) -> i32;"));
    assert!(rs.contains(
        "pub unsafe extern \"C\" fn dk_ui_toast(_a0: *mut u8, _a1: *const u8) -> i32 { -1 as _ }"
    ));
    assert!(rs.contains(
        "pub unsafe extern \"C\" fn dk_ui_menu_new(_a0: *mut u8, _a1: *const u8) -> *mut u8 { 0 as _ }"
    ));
    assert!(rs.contains("pub unsafe extern \"C\" fn dk_ui_menu_close(_a0: *mut u8) { }"));
    assert!(rs.contains(
        "(\"dk_ui_menu_new\", addresses[0] as usize, absent::dk_ui_menu_new as usize, \"core/ui\"),"
    ));
    // core/input has a stub too; the row names the module the boot report asks for
    // the row's index follows the table order, so the test finds it by name
    let row = rs
        .lines()
        .find(|l| l.contains("(\"dk_input_key\", addresses["))
        .expect("dk_input_key row");
    let index = row
        .split("addresses[")
        .nth(1)
        .unwrap()
        .split(']')
        .next()
        .unwrap();
    assert!(index.parse::<usize>().is_ok());
    assert!(row.contains(&format!(
        "addresses[{index}] as usize, absent::dk_input_key as usize, \"core/input\"),"
    )));
    // the runtime's own table is the imports without `requires`
    assert!(rs.contains("pub const BUILTIN_NAMES"));
    assert!(!rs.contains("\"remote_enabled\""));
    // an absent value that does not fit the return type, or without requires, is refused
    let broken = text.replacen("absent = \"-1\"", "absent = \"void\"", 1);
    assert_ne!(broken, text);
    assert!(render(&broken).is_err());
    let broken = text.replacen("requires = \"core/ui\"\nabsent", "absent", 1);
    assert_ne!(broken, text);
    assert!(render(&broken).is_err());
}

#[test]
fn service_imports_have_a_service_a_context_a_since_and_a_missing_stub() {
    let text = sdk_text();
    let files = render(&text).unwrap();
    let rs = &under(&files, "runtime/core/sdk/src/gen_sdk/");
    let h = &under(&files, "sdk/include/dk/gen/imports/");
    // the prototype, the context and the minor come from the toml; a handle is an opaque type
    assert!(h.contains("typedef struct dk_settings dk_settings;"));
    assert!(h.contains("int32_t dk_settings_open(dk_module_ctx *ctx, dk_settings **out);"));
    assert!(h.contains("typedef int32_t dk_io_step_fn(void *arg);"));
    assert!(h.contains("typedef struct dk_page_state dk_page_state;"));
    assert!(h.contains("typedef void dk_page_draw_fn(void *arg, const dk_canvas *canvas, const dk_page_state *state);"));
    assert!(h.contains("@since runtime 0.7.0"));
    assert!(h.contains("@note Context: init."));
    assert!(h.contains("@note Context: io-step."));
    assert!(h.contains(
        "Needs core/usb-bulk: without it the import binds to a stub that returns DK_E_MISSING."
    ));
    // a module that is not in the image gives DK_E_MISSING (E_MISSING of [load.status]) from `_open`; the accessor's stub records its provider as the module's need before it returns DK_E_MISSING; a void call does nothing
    assert!(rs.contains(
        "pub unsafe extern \"C\" fn dk_usb_bulk_open(_a0: *mut u8, _a1: *mut *mut u8) -> i32 { crate::loader::stub_missing(\"core/usb-bulk\"); -73 as _ }"
    ));
    assert!(
        rs.contains("pub unsafe extern \"C\" fn dk_ui_menu_open(_a0: *mut u8) -> i32 { -73 as _ }")
    );
    assert!(rs.contains("pub unsafe extern \"C\" fn dk_ui_menu_close(_a0: *mut u8) { }"));
    // the Api table is gone: no generated header of it, no `Api` struct
    assert!(!files.iter().any(|f| f.0.ends_with("gen/api.h")));
    assert!(!rs.contains("pub struct Api"));
    // only a compiler helper may have no service: an import without one is refused
    let broken = text.replacen(
        "name = \"dk_alloc\"\nservice = \"runtime\"\nsince = \"0.7.0\"\ncontext = \"any\"\n",
        "name = \"dk_alloc\"\n",
        1,
    );
    assert_ne!(broken, text);
    assert!(render(&broken).is_err());
    // the packer's table
    let infos = sdkgen::import_infos();
    assert_eq!(infos["dk_usb_bulk_open"].service, "usb_bulk");
    assert_eq!(infos["dk_files_write"].context, "io-step");
    assert!(!infos.contains_key("memcpy"));
    // service, since and context come together, with names the toml lists, and since is a runtime version that exists (not above the runtime's)
    for (from, to) in [
        (
            "service = \"usb_bulk\"\nsince = \"0.7.0\"\ncontext = \"init\"",
            "service = \"usb_bulk\"\nsince = \"0.7.0\"",
        ),
        ("service = \"usb_bulk\"", "service = \"modem\""),
        ("context = \"io-step\"", "context = \"anywhere\""),
        (
            "since = \"0.7.0\"\ncontext = \"isr\"",
            "since = \"0.99.0\"\ncontext = \"isr\"",
        ),
        (
            "since = \"0.7.0\"\ncontext = \"isr\"",
            "since = \"7\"\ncontext = \"isr\"",
        ),
        (
            "requires = \"core/ui\"\nabsent = \"missing\"",
            "requires = \"core/ui\"\nabsent = \"nope\"",
        ),
    ] {
        let broken = text.replacen(from, to, 1);
        assert_ne!(broken, text, "{from}");
        assert!(render(&broken).is_err(), "{from}");
    }
    // a void call has no `missing` stub
    let broken = text.replacen(
        "params = { m = \"an open menu\" }\nrequires = \"core/ui\"\nabsent = \"void\"",
        "params = { m = \"an open menu\" }\nrequires = \"core/ui\"\nabsent = \"missing\"",
        1,
    );
    assert_ne!(broken, text);
    assert!(
        render(&broken)
            .unwrap_err()
            .0
            .contains("does not fit the return type")
    );
}

#[test]
fn the_span_owners_are_the_runtimes_phases_and_poll_slots() {
    // `[spans]` of the contract names what the debug module's span table and the host show: it must match the runtime's own constants
    let toml = sdk_text();
    let line = |key: &str| {
        toml.lines()
            .find(|l| l.starts_with(key))
            .unwrap_or_else(|| panic!("sdk/decl has no {key}"))
            .split('#')
            .next()
            .unwrap()
            .split('=')
            .nth(1)
            .unwrap()
            .trim()
            .to_string()
    };
    let phases = line("phases = [");
    let n_phases = phases.matches('"').count() / 2;
    let abi = std::fs::read_to_string(root().join("runtime/core/abi/src/service.rs")).unwrap();
    let block = abi.split("pub mod tick_phase {").nth(1).unwrap();
    let block = block.split('}').next().unwrap();
    assert_eq!(block.matches("pub const ").count(), n_phases);
    let state = std::fs::read_to_string(root().join("runtime/core/src/rs/src/state.rs")).unwrap();
    assert!(state.contains(&format!("pub const POLLS: usize = {};", line("polls = "))));
}

#[test]
fn the_service_abi_hash_follows_every_byte_and_the_file_name_and_is_never_zero() {
    let a = sdkgen::svc_abi_hash(&[("x.rs", b"fn a() {}"), ("y.rs", b"")]);
    assert_eq!(
        a,
        sdkgen::svc_abi_hash(&[("x.rs", b"fn a() {}"), ("y.rs", b"")])
    );
    // one byte, the name, the order and the split between two files each change it
    assert_ne!(
        a,
        sdkgen::svc_abi_hash(&[("x.rs", b"fn b() {}"), ("y.rs", b"")])
    );
    assert_ne!(
        a,
        sdkgen::svc_abi_hash(&[("z.rs", b"fn a() {}"), ("y.rs", b"")])
    );
    assert_ne!(
        a,
        sdkgen::svc_abi_hash(&[("y.rs", b""), ("x.rs", b"fn a() {}")])
    );
    assert_ne!(
        sdkgen::svc_abi_hash(&[("x", b"ab"), ("y", b"")]),
        sdkgen::svc_abi_hash(&[("x", b"a"), ("y", b"b")])
    );
    assert_ne!(sdkgen::svc_abi_hash(&[]), 0);
}

#[test]
fn a_bad_wrapper_is_refused() {
    let text = sdk_text();
    // a pure wrapper cannot convert a callback: the function must name its hand-written module (`wrapper = "builder"` on a callback import, dropped)
    let marks = text.matches("wrapper = \"builder\"\n").count();
    let refused = (0..marks).any(|k| {
        let at = text
            .match_indices("wrapper = \"builder\"\n")
            .nth(k)
            .unwrap()
            .0;
        let bad = format!(
            "{}{}",
            &text[..at],
            &text[at + "wrapper = \"builder\"\n".len()..]
        );
        render(&bad)
            .err()
            .is_some_and(|e| e.0.contains("pure wrapper cannot take the callback"))
    });
    assert!(refused);
    // `wrapper` goes with `provided`
    let bad = text.replacen(
        "name = \"dk_debug_poll\"\n",
        "name = \"dk_debug_poll\"\nwrapper = \"fw\"\n",
        1,
    );
    assert_ne!(bad, text);
    let e = render(&bad).unwrap_err().0;
    assert!(e.contains("`wrapper`"), "{e}");
}

#[test]
fn the_processor_part_floor_has_the_major_and_minor_of_the_runtime_version() {
    let text = sdk_text();
    // the checked-in file passes (every parse in this file already needs that); a MINOR bump of `version` without `processor_part` is refused
    let version = text
        .lines()
        .find(|l| l.starts_with("version = \""))
        .and_then(|l| l.split('"').nth(1))
        .unwrap();
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().unwrap()).collect();
    let next = format!("{}.{}.0", parts[0], parts[1] + 1);
    let bumped = text.replacen(
        &format!("version = \"{version}\""),
        &format!("version = \"{next}\""),
        1,
    );
    assert_ne!(bumped, text);
    let e = sdkgen::fx(&bumped).err().expect("a stale floor is refused");
    assert!(
        e.to_string()
            .contains("processor_part has another MAJOR.MINOR"),
        "{e}"
    );
}

#[test]
fn the_array_sizes_of_the_services_and_hosts_come_from_the_limits() {
    // One number per limit: a changed `[limits.max]` value reaches the services (`gen_sdk.rs`), the hosts (`gen_proto/limits.ts`, `gen_limits.rs`) and the C header.
    let text = sdk_text();
    let max = sdkgen::limits_max();
    let changed = text
        .replacen(
            &format!("machine_types = {}", max.machine_types),
            "machine_types = 33",
            1,
        )
        .replacen(
            &format!("shortcut_bindings = {}", max.shortcut_bindings),
            "shortcut_bindings = 17",
            1,
        )
        .replacen(
            &format!("machine_pages = {}", max.machine_pages),
            "machine_pages = 15",
            1,
        )
        .replacen(
            &format!("lfo_waves = {}", max.lfo_waves),
            "lfo_waves = 31",
            1,
        );
    assert_ne!(changed, text);
    let out = render(&changed).unwrap();
    let get = |path: &str| {
        &out.iter()
            .find(|(p, _)| p.ends_with(path))
            .unwrap_or_else(|| panic!("no output {path}"))
            .1
    };
    let sdk = get("gen_sdk/limits.rs");
    assert!(sdk.contains("MACHINE_TYPES: usize = 33;"));
    assert!(sdk.contains("SHORTCUT_BINDINGS: usize = 17;"));
    assert!(sdk.contains("MACHINE_PAGES: usize = 15;"));
    assert!(sdk.contains("LFO_WAVES: usize = 31;"));
    assert!(get("gen_proto/limits.ts").contains("MAX_MACHINE_TYPES = 33;"));
    assert!(get("gen_limits.rs").contains("MAX_SHORTCUT_BINDINGS: u32 = 17;"));
    assert!(get("limits.h").contains("DK_MAX_MACHINE_PAGES 15"));
    // the record ceiling is the module count
    let selection = text.replacen(
        &format!("modules = {}", max.modules),
        &format!("modules = {}", max.modules - 1),
        1,
    );
    let out = render(&selection).unwrap();
    let ts = out
        .iter()
        .find(|(p, _)| p.ends_with("gen_proto/limits.ts"))
        .unwrap();
    assert!(ts.1.contains(&format!("REC_CEIL = {};", max.modules - 1)));
}

/// The first import of a new service is written before its generated `[[service]]` row exists: with no row of a service that has a manifest, the contract still renders, and the
/// row of the service of an import (the sequencer's `dk_sequencer_open`, whose service has a manifest) comes back.
#[test]
fn an_import_whose_service_row_is_generated_from_a_manifest_parses_before_the_row_exists() {
    let text = sdk_text();
    let mut bare = String::new();
    for c in dkdecl::chunk::chunks(&text) {
        if c.top() != "service" || c.name() == Some("svc-test") {
            bare.push_str(&c.text);
        }
    }
    assert!(
        bare.contains("dk_sequencer_open") && !bare.contains("name = \"sequencer\"\n"),
        "the import is written, its row is not"
    );
    let out = render(&bare).expect("the file renders with no generated rows");
    assert_eq!(
        out,
        render(&text).unwrap(),
        "the rows come back as committed"
    );
}

#[test]
fn a_generated_file_that_is_no_longer_emitted_is_an_orphan() {
    let dir = tempfile::tempdir().unwrap();
    for f in [
        "sdk/include/dk/gen/imports/ui.h",
        "sdk/include/dk/gen/imports/old.h",
        "runtime/core/sdk/src/gen_sdk/api/gone.rs",
    ] {
        let p = dir.path().join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "").unwrap();
    }
    let emitted = vec!["sdk/include/dk/gen/imports/ui.h".to_string()];
    assert_eq!(
        sdkgen::orphans(dir.path(), &emitted),
        [
            "runtime/core/sdk/src/gen_sdk/api/gone.rs",
            "sdk/include/dk/gen/imports/old.h"
        ]
    );
}

#[test]
fn an_import_documents_its_parameters_in_the_header_and_a_stray_name_is_refused() {
    let text = sdk_text();
    let h = &under(&render(&text).unwrap(), "sdk/include/dk/gen/imports/ui.h");
    // a documented parameter carries its text, an undocumented one its bare name
    let at = h.find("int32_t dk_ui_toast(").unwrap();
    let comment = &h[..at];
    let comment = &comment[comment.rfind("/**").unwrap()..];
    assert!(comment.contains(" * @param text "), "{comment}");
    assert!(comment.contains(" * @return "), "{comment}");
    // a params key that is no parameter of the sig fails the check
    let stray = text.replacen(", text = \"the message", ", nope = \"the message", 1);
    assert_ne!(stray, text);
    assert!(render(&stray).unwrap_err().0.contains("not a parameter"));
}
