//! `patchkit-tools` command line: the host commands of patchkit that shape no device byte.

use patchkit::cli_args::{find_root, library_source};
use patchkit::error::{Error, Result};
use patchkit::module::Library;
use patchkit_tools::{core_list, size_budget};
use patchkit_tools::{
    catalog_check, coverage_cli, records_check, size_cli, storedump, svccheck, uses, wire_cli,
    workbench_cli,
};
use std::path::PathBuf;

const USAGE: &str = "usage: patchkit-tools [--root DIR] COMMAND ...

  size    [--set NAME] [--device SHORT,...] [--firmware FILE]... [--no-drop-one] [--runtime-object FILE] [--top N] [--json] [--baseline FILE] [--write-baseline FILE]
                                         size gate: stored container of the set and of core/runtime with its requires against container_max (measured past the limit),
                                         drop-one saving per module, the runtime object by crate and module (docs/PATCHING.md \"Size gate\")
  size-budget [--write] [--json]         the size gate: the flashed part per device, the system package and each service file against
                                         config/size-budget.json; growth fails (docs/ENGINEERING.md \"Size budget\")
  core-list check | declare needs-this-core | declare still-runs REASON
                                         the cores that the system package runs on, patchkit-module syspkg/cores.toml (docs/DEVELOPMENT.md)
  uses    set --id MODULE --device SHORT [--dsp-cost-voice N] [--dsp-cost-fx N]   write the measured DSP cost (instructions per block) into
                                         [uses.<device>] of the module's module.toml (only those lines change; comments stay); prints wrote/unchanged PATH
  records --problems FILE|-              the block's records against the rule of the service that owns each kind (Records::validate): prints the problems as a
                                         JSON array (`[]` when good; exit 0 either way, 1 only on an error; the decoded rows are `patchkit records --json`)
  imports [--json] FILE.dkm...           the SDK imports (runtime and service calls) each file links, from its import table
  coverage --sdk sdk/decl [--allow FILE] [--json] FILE.dkm...   the [[import]] entries of sdk/decl that the files link, by service;
                                         exit 1 when one is neither linked nor in the allow-list (docs/TESTING.md, SDK-surface coverage)
  store dump IMAGE [--device dt2|dn2] [--overlay FILE] [--base-sector N] [--json]   digikit's own data on a card image or a raw sector dump:
                                         the store header and files, the selection record, the settings record (both copies, the one in use,
                                         every entry decoded); `store dump --record FILE` reads one settings record file (docs/design/digikit-store.md)
  workbench-ts MODDIR [--write|--check]  the files MODDIR/workbench/gen/ holds: settings.ts and workbench_descriptor.h from MODDIR/workbench.toml,
                                         generators.ts and the C of the generators (<name>_params.h, <name>_generator.c, generators_table.c) from
                                         MODDIR/generators/*/generator.toml, and from MODDIR/workbench/*.proto the protobuf-es files <name>_pb.js
                                         and .d.ts and <name>.methods (needs node): their paths printed, written (--write; refuses a removed or
                                         reordered method), or checked (--check: exit 1 and the paths when missing or different). A module with
                                         none of them has nothing to do.
                                         --tree DIR: every module under DIR only.
  wire    ...                            the wire format of a module's protobuf files (packages/patchkit-tools/src/wire_cli.rs)
  service-check DIR... [--sdk sdk/decl]
                                         the structure check of a service crate (services/NAME): layout, one exported entry,
                                         declarations equal to the manifest in sdk/decl (`module:check service/NAME`)
  syspkg envelope --out FILE              this checkout's system package as `wb transfer update` and the apps read it
  syspkg install [FILE.dksp] (--port NAME | --emulator SOCKET)
                                         recover module support on a matching core-only runtime; use this build's package when FILE.dksp is omitted
  flash   STOCK.syx (--port NAME | --emulator SOCKET) [--restore] [--set NAME] [--dry-run] [--save OUT.syx] [--yes]
                                         patch the stock file with the device's patch set, check the image and the messages the way the
                                         device's OS UPGRADE receiver does, send and verify the image, then install its system package when the image includes the runtime;
                                         --restore sends the stock file itself; --dry-run only checks (docs/PATCHING.md, \"Flashing\")
  catalog-check                          validate all committed module manifests and requires, that generation from the explicit core
                                         manifests equals a full scan, that each service object's source hash reads the abi boundary
                                         files and that each record kind has an owner rule; host only: no builds or firmware are read
";

fn run(root: PathBuf, args: &[String]) -> Result<()> {
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let rest = args.get(1..).unwrap_or(&[]);
    match cmd {
        "catalog-check" => {
            if !rest.is_empty() {
                return Err(Error(
                    "catalog-check takes no arguments (use --root DIR before the command)".into(),
                ));
            }
            let count = Library::catalog_check(&root)?;
            let generated = catalog_check::core_generation(&root)?;
            catalog_check::abi_boundaries(&root)?;
            catalog_check::record_owners()?;
            println!(
                "catalog ok: {count} module manifests, {generated} generated files of the core modules, abi boundary files, record owners"
            );
        }
        "store" => {
            if rest.first().map(String::as_str) != Some("dump") {
                return Err(Error(USAGE.into()));
            }
            storedump::run(&rest[1..]).map_err(Error)?;
        }
        "workbench-ts" => workbench_cli::run(&root, rest)?,
        "service-check" => svccheck::run(rest)?,
        #[cfg(feature = "midi")]
        "syspkg" if rest.first().is_some_and(|arg| arg == "install") => {
            patchkit_tools::flash_cli::recover_system_package(&root, &rest[1..])?;
        }
        "syspkg" if rest.first().is_some_and(|arg| arg == "envelope") => {
            patchkit::syspkg::run_envelope(&root, &rest[1..])?;
        }
        #[cfg(feature = "midi")]
        "flash" => patchkit_tools::flash_cli::run(&root, &library_source(rest), rest)?,
        "records" => records_check::run(rest)?,
        "wire" => wire_cli::run(rest)?,
        "size" => size_cli::run(&root, rest)?,
        "size-budget" => size_budget::run(&root, rest)?,
        "core-list" => core_list::run(&root, rest)?,
        "uses" => uses::run(&root, rest)?,
        "imports" => coverage_cli::run_imports(rest)?,
        "coverage" => coverage_cli::run_coverage(rest)?,
        _ => {
            eprint!("{USAGE}");
            std::process::exit(2);
        }
    }
    Ok(())
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut given = None;
    if args.first().is_some_and(|a| a == "--root") && args.len() >= 2 {
        given = Some(args[1].clone());
        args.drain(0..2);
    }
    if let Err(e) = run(find_root(given), &args) {
        eprintln!("patchkit-tools: {e}");
        std::process::exit(1);
    }
}
