//! [`modules_declaring`] and [`packed_declaration`]: the modules of the repository that have a table of one kind, and the entries of a packed one as the system package gives
//! them, for the contract cases that every such module must fulfil (docs/design/parameter-table.md section 5). Found by convention, so a new module gets the cases with no test to write: a folder with a
//! `module.toml` whose committed id list (`build/gen/declared_ids.txt`, which the packer requires of a module with tables) has a line of the kind.
//! `tools/nx/module-manifests.mjs` (`modulesDeclaring`) reads the same convention for the build graph, so the files are packed before the cases run.
use crate::DeclaredFake;
use std::path::{Path, PathBuf};

/// One module with a table.
pub struct DeclaredModule {
    /// The last part of its id: the name of its packed file.
    pub leaf: String,
    /// The devices its ports name (`dt2`, `dn2`, `st`).
    pub devices: Vec<String>,
    /// The ids its list holds for the kind, in table order.
    pub ids: Vec<String>,
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The folders under `dir` that hold a `module.toml`.
fn module_folders(dir: &Path, found: &mut Vec<PathBuf>) {
    if dir.join("module.toml").is_file() {
        found.push(dir.into());
        return;
    }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            module_folders(&entry.path(), found);
        }
    }
}

fn quoted(line: &str) -> impl Iterator<Item = &str> {
    line.split('"').skip(1).step_by(2)
}

/// The value line of `key` in a manifest.
fn value<'a>(manifest: &'a str, key: &str) -> Option<&'a str> {
    manifest
        .lines()
        .find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix('='))
}

/// The modules whose id list has a line of `kind` (`machine`, `effect`), by folder.
pub fn modules_declaring(kind: &str) -> Vec<DeclaredModule> {
    let mut folders = Vec::new();
    for root in ["modules", "tests/fixtures/modules"] {
        module_folders(&repo().join(root), &mut folders);
    }
    folders.sort();
    let module = |folder: &PathBuf| {
        let list = std::fs::read_to_string(folder.join("build/gen/declared_ids.txt")).ok()?;
        let ids: Vec<String> = list
            .lines()
            .filter_map(|line| line.strip_prefix(kind)?.strip_prefix(' '))
            .map(String::from)
            .collect();
        if ids.is_empty() {
            return None;
        }
        let manifest = std::fs::read_to_string(folder.join("module.toml")).expect("module.toml");
        let id = value(&manifest, "id")
            .and_then(|v| quoted(v).next())
            .expect("an id");
        let mut devices: Vec<String> = value(&manifest, "ports")
            .into_iter()
            .flat_map(quoted)
            .filter_map(|port| port.split('-').next().map(String::from))
            .collect();
        devices.dedup();
        Some(DeclaredModule {
            leaf: id.rsplit('/').next().unwrap_or(id).into(),
            devices,
            ids,
        })
    };
    folders.iter().filter_map(module).collect()
}

/// The entries of `module`'s packed file for `device`, read from its image as the loader places it (relocated to a device address, with its bss) by the decode of the system
/// package.
///
/// # Panics
/// The file is not built (`<module>:pack`), is not a module the loader takes or declares a table the device refuses; its ids are not those of the committed list.
pub fn packed_declaration(module: &DeclaredModule, device: &str, kind: &str) -> DeclaredFake {
    let path = repo().join(format!("dist/modules/{device}/{}.dkm", module.leaf));
    let file =
        std::fs::read(&path).unwrap_or_else(|_| panic!("missing {path:?}: pack the module first"));
    // SAFETY: `file` holds its length, and lives past the reads of its relocations
    let (head, relocations) = unsafe {
        let head = dkrt_abi::image::head(file.as_ptr(), file.len() as u32)
            .unwrap_or_else(|e| panic!("{path:?}: status {e}"));
        let relocations = dkrt_abi::image::BaseRelocations::of(file.as_ptr(), &head);
        (head, relocations)
    };
    let mut image = file[head.image_off as usize..][..head.image_size as usize].to_vec();
    for at in (0..image.len().saturating_sub(3)).step_by(2) {
        let bases = relocations.bases_at(at as u32);
        if bases != 0 {
            let word = &mut image[at..at + 4];
            let placed = u32::from_be_bytes([word[0], word[1], word[2], word[3]])
                .wrapping_add(PLACED_AT.wrapping_mul(bases));
            word.copy_from_slice(&placed.to_be_bytes());
        }
    }
    image.resize((head.image_size + head.bss) as usize, 0);
    let be = |at: u32| u32::from_be_bytes(file[at as usize..][..4].try_into().unwrap()) as usize;
    let table = &file[be(dkheader::H_REG_OFF)..][..be(dkheader::H_REG_SIZE)];
    let header = dkheader::PackageHeader::parse(table).expect("a header table");
    let exports = header
        .items(dkheader::tag::EXPORTS)
        .map_or(Vec::new(), |(_, items)| items.to_vec());
    let declared = DeclaredFake::decode(PLACED_AT, &mut image, &exports)
        .unwrap_or_else(|e| panic!("{path:?}: {e:?}"));
    let ids: Vec<u32> = match kind {
        "machine" => declared.machines.iter().map(|m| m.id).collect(),
        "effect" => declared.effects.iter().map(|e| e.id).collect(),
        other => panic!("no table of {other}"),
    };
    let committed: Vec<u32> = module
        .ids
        .iter()
        .map(|id| dkheader::name_hash(id))
        .collect();
    assert_eq!(ids, committed, "{path:?}: the committed id list");
    declared
}

/// Where a packed module's image is taken to lie: the base of the contract suite's modules.
const PLACED_AT: u32 = 0x4000;
