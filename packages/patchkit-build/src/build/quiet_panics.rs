//! A crate whose panic handler reads nothing of the `PanicInfo` (`dkrt-svc-rt`, so every service file) keeps its panics and drops their messages.
//!
//! `core`'s panic functions (bounds check, slice index, `unwrap`, `expect`) build a message for the handler, which pulls `core::fmt` and its
//! tables into the object: about 2.8 KB in each service. The build weakens those functions in `core` and puts one jump to the handler under all
//! their names. The checks stay where they are; only what runs after a failed one is shorter. The return address of the site is still on the
//! stack at the handler, which is what a panic record keeps.
//!
//! Such an object must not link `core::fmt` at all: a new panic function of the toolchain, or code that formats, fails the build.

use super::toolchain::{self as tc, Env};
use crate::error::*;
use object::BigEndian;
use object::elf;
use object::read::elf::{FileHeader, SectionHeader, Sym};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Raise it when the stubs or the list of names change: it is part of the key of an object built this way.
pub(super) const GENERATION: u32 = 2;

/// The functions of `core` that only report a panic and never return. A name missing here shows as `core::fmt` in the object ([`check`]) or as
/// some bytes more. A name of a function that returns must never be in it: its callers would end in the panic handler.
const REPORTERS: [&str; 17] = [
    "expect_failed",
    "len_mismatch_fail",
    "panic",
    "panic_already_borrowed",
    "panic_already_mutably_borrowed",
    "panic_bounds_check",
    "panic_cannot_unwind",
    "panic_fmt",
    "panic_in_cleanup",
    "panic_misaligned_pointer_dereference",
    "panic_nounwind",
    "panic_nounwind_fmt",
    "panic_null_pointer_dereference",
    "slice_error_fail",
    "slice_index_fail",
    "unwrap_failed",
    // the prefix of the checks of the compiler (division by zero, overflow)
    "panic_const_",
];

/// The last identifier of a plain (not generic, not `impl`) path symbol of `core` in Rust's v0 mangling: `_RNvNtCs.._4core9panicking5panic`.
fn core_function(symbol: &str) -> Option<&str> {
    if !symbol.starts_with("_RNv") || symbol.starts_with("_RNvX") || !symbol.contains("_4core") {
        return None;
    }
    let bytes = symbol.as_bytes();
    (1..bytes.len()).find_map(|end| {
        let start = bytes[..end]
            .iter()
            .rposition(|b| !b.is_ascii_digit())
            .map_or(0, |i| i + 1);
        let length: usize = symbol[start..end].parse().ok()?;
        (length == symbol.len() - end).then(|| &symbol[end..])
    })
}

fn reports_a_panic(symbol: &str) -> bool {
    core_function(symbol).is_some_and(|name| {
        REPORTERS
            .iter()
            .any(|r| name == *r || (r.ends_with('_') && name.starts_with(r)))
    })
}

fn defined_symbols(env: &Env, object: &Path, demangle: bool) -> Result<Vec<String>> {
    let demangle = if demangle {
        "--demangle"
    } else {
        "--no-demangle"
    };
    let args = vec![
        demangle.to_string(),
        "--defined-only".into(),
        object.display().to_string(),
    ];
    let r = tc::run(&env.m68k("nm")?, &args, None)?;
    // `value kind name`; a demangled name has spaces
    Ok(r.stdout
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, ' ');
            let (_, _, name) = (parts.next()?, parts.next()?, parts.next()?);
            Some(name.to_string())
        })
        .collect())
}

/// The compiler calls a function of its own compilation unit through the symbol of the function's section, which a second definition of the
/// name does not reach. Point those relocations of the object `data` at the reporter's own symbol.
fn name_references(data: &mut [u8]) -> object::read::Result<()> {
    let endian = BigEndian;
    let mut patches: Vec<(usize, u32)> = vec![];
    {
        let header = elf::FileHeader32::<BigEndian>::parse(&*data)?;
        let sections = header.sections(endian, &*data)?;
        let symbols = sections.symbols(endian, &*data, elf::SHT_SYMTAB)?;
        // section index -> the symbol of the reporter that starts it
        let mut reporters = BTreeMap::new();
        for (index, symbol) in symbols.iter().enumerate() {
            let name = symbol.name(endian, symbols.strings())?;
            if symbol.st_type() == elf::STT_FUNC
                && symbol.st_value(endian) == 0
                && std::str::from_utf8(name).is_ok_and(reports_a_panic)
            {
                reporters.insert(symbol.st_shndx(endian), index as u32);
            }
        }
        for section in sections.iter() {
            let Some((relocs, _)) = section.rela(endian, &*data)? else {
                continue;
            };
            let at = section.sh_offset(endian) as usize;
            for (i, reloc) in relocs.iter().enumerate() {
                let Some(symbol) = symbols.iter().nth(reloc.r_sym(endian) as usize) else {
                    continue;
                };
                if symbol.st_type() == elf::STT_SECTION
                    && reloc.r_addend.get(endian) == 0
                    && let Some(named) = reporters.get(&symbol.st_shndx(endian))
                {
                    // `r_info` of the 12-byte entry: symbol index and type
                    let info = (named << 8) | reloc.r_type(endian);
                    patches.push((at + 12 * i + 4, info));
                }
            }
        }
    }
    for (at, info) in patches {
        data[at..at + 4].copy_from_slice(&info.to_be_bytes());
    }
    Ok(())
}

/// Weaken `core`'s reporters in the static library `lib` and give an object, in `work`, with a jump to the crate's panic handler under their
/// names. It goes before the library on the link line.
pub(super) fn redirect(env: &Env, lib: &Path, members: &[PathBuf], work: &Path) -> Result<PathBuf> {
    for member in members.iter().filter(|m| {
        m.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("core-"))
    }) {
        let mut data = tc::read(member)?;
        name_references(&mut data).map_err(|e| err!("{}: {e}", member.display()))?;
        std::fs::write(member, data).map_err(|e| err!("{}: {e}", member.display()))?;
        let args = [
            "r".to_string(),
            tc::canon(lib).display().to_string(),
            member.display().to_string(),
        ];
        tc::run(&env.m68k("ar")?, &args, None)?;
    }
    let symbols = defined_symbols(env, lib, false)?;
    let handler = symbols
        .iter()
        .find(|s| s.ends_with("7___rustc17rust_begin_unwind"))
        .ok_or_else(|| err!("{}: no panic handler", lib.display()))?;
    let mut reporters: Vec<&String> = symbols.iter().filter(|s| reports_a_panic(s)).collect();
    reporters.sort();
    reporters.dedup();
    let mut weaken: Vec<String> = reporters
        .iter()
        .flat_map(|s| ["-W".to_string(), s.to_string()])
        .collect();
    weaken.push(lib.display().to_string());
    tc::run(&env.m68k("objcopy")?, &weaken, None)?;
    let mut source = String::from("    .section .text.dk_quiet_panic,\"ax\",@progbits\n");
    for s in &reporters {
        source.push_str(&format!("    .globl {s}\n{s}:\n"));
    }
    source.push_str(&format!("    jmp ({handler}).l\n"));
    let (asm, object) = (work.join("quiet-panics.s"), work.join("quiet-panics.o"));
    std::fs::write(&asm, source).map_err(|e| err!("{}: {e}", asm.display()))?;
    tc::run(
        &env.m68k("as")?,
        &[
            "-mcpu=54418".into(),
            "-o".into(),
            object.display().to_string(),
            asm.display().to_string(),
        ],
        None,
    )?;
    Ok(object)
}

/// The linked object holds no formatting code of `core::fmt`. The empty stand-in that `-Zfmt-debug=none` puts for a `{:?}` argument is not
/// formatting code.
pub(super) fn check(env: &Env, object: &Path, what: &Path) -> Result<()> {
    let found: Vec<String> = defined_symbols(env, object, true)?
        .into_iter()
        .filter(|s| s.contains("core::fmt::") && !s.contains("new_debug_noop"))
        .collect();
    if found.is_empty() {
        return Ok(());
    }
    Err(err!(
        "{}: the object links core::fmt ({}); a panic here shows no message, so formatting is dead weight: remove the format_args!, write! or \
         formatted panic!, or add a new panic function of core to quiet_panics.rs",
        what.display(),
        found[..found.len().min(3)].join(", ")
    ))
}

#[cfg(test)]
mod tests;
