use super::*;
use crate::workspace::create::{Create, create};
use digi_control::cards::build_card_with;
use emmc_card::RandomAccessRead;
use plusdrive_format::{
    card_layout, current_selection, decode_selection, read_store, read_store_file,
};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    sync::Mutex,
};

fn plan(json: serde_json::Value) -> Prepared {
    serde_json::from_value(json).unwrap()
}

/// A card image file as the card build writes it, read where the test asks.
struct ImageFile(Mutex<fs::File>, u64);

impl RandomAccessRead for ImageFile {
    fn len(&self) -> u64 {
        self.1
    }
    fn read_at(&self, offset: u64, out: &mut [u8]) -> usize {
        let mut file = self.0.lock().unwrap();
        out.fill(0);
        file.seek(SeekFrom::Start(offset)).unwrap();
        file.read(out).unwrap_or(0)
    }
}

/// The names, sizes and modification times of every file under `dir`.
fn snapshot(dir: &Path) -> Vec<(String, u64, std::time::SystemTime)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(here) = stack.pop() {
        for entry in fs::read_dir(&here).unwrap() {
            let entry = entry.unwrap();
            let meta = entry.metadata().unwrap();
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                out.push((
                    entry.path().display().to_string(),
                    meta.len(),
                    meta.modified().unwrap(),
                ));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn the_host_reads_the_files_of_the_plan_from_its_own_store() {
    let library = tempfile::tempdir().unwrap();
    fs::create_dir_all(library.path().join("dev")).unwrap();
    fs::write(library.path().join("dev/fx.dks"), b"service").unwrap();
    let prepared = plan(serde_json::json!({
        "files": [
            { "path": "digikit/system.dksp", "from": { "kind": "package" } },
            { "path": "services/fx.dks", "from": { "kind": "library", "device": "dev", "file": "fx.dks" } },
        ],
        "selection": ["modules/machine/a-b.dkm"],
    }));
    let additions = prepared
        .read(library.path(), || Ok(b"package".to_vec()))
        .unwrap();
    let held: Vec<_> = additions
        .store
        .iter()
        .map(|f| (f.path.as_str(), f.bytes.as_slice()))
        .collect();
    assert_eq!(
        held,
        [
            ("digikit/system.dksp", &b"package"[..]),
            ("services/fx.dks", &b"service"[..])
        ]
    );
    assert_eq!(
        additions.selection.as_deref(),
        Some(&["modules/machine/a-b.dkm".to_string()][..])
    );
}

#[test]
fn a_plan_that_leaves_the_store_or_the_library_is_refused() {
    let library = tempfile::tempdir().unwrap();
    let from_library = |path: &str, file: &str| {
        plan(serde_json::json!({
            "files": [{ "path": path, "from": { "kind": "library", "device": "dev", "file": file } }],
            "selection": [],
        }))
    };
    for prepared in [
        from_library("../x.dks", "fx.dks"),
        from_library("services/fx.dks", "../../secret.dks"),
        plan(serde_json::json!({ "files": [], "selection": ["/etc/passwd"] })),
    ] {
        assert!(prepared.read(library.path(), || Ok(vec![])).is_err());
    }
}

#[test]
fn a_card_built_with_additions_holds_them_and_leaves_the_folder_as_it_was() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("digikit/services")).unwrap();
    fs::write(folder.path().join("kick.wav"), b"samples").unwrap();
    fs::write(folder.path().join("digikit/services/fx.dks"), [3u8; 500]).unwrap();
    fs::write(folder.path().join("digikit/services/kept.dks"), [4u8; 400]).unwrap();
    fs::write(
        folder.path().join("digikit/selection.txt"),
        b"modules/machine/old.dkm\n",
    )
    .unwrap();
    let before = snapshot(folder.path());
    let library = tempfile::tempdir().unwrap();
    fs::create_dir_all(library.path().join("dev")).unwrap();
    fs::write(library.path().join("dev/fx.dks"), [1u8; 900]).unwrap();
    fs::write(library.path().join("dev/someone-pluck.dkm"), [2u8; 1300]).unwrap();
    let additions = plan(serde_json::json!({
        "files": [
            { "path": "digikit/system.dksp", "from": { "kind": "package" } },
            { "path": "services/fx.dks", "from": { "kind": "library", "device": "dev", "file": "fx.dks" } },
            { "path": "modules/machine/someone-pluck.dkm", "from": { "kind": "library", "device": "dev", "file": "someone-pluck.dkm" } },
        ],
        // what the page sends: the folder's own selection, then the plan's modules (`planCard`)
        "selection": ["modules/machine/old.dkm", "modules/machine/someone-pluck.dkm"],
    }))
    .read(library.path(), || Ok(vec![7; 3000]))
    .unwrap();
    // a card with no path filesystem takes only the store and the slots: no firmware is read for it
    let (device, store) = device_profile::Registry::load()
        .unwrap()
        .devices()
        .iter()
        .filter_map(|d| card_layout(&d.short).ok().map(|l| (d.short.clone(), l)))
        .find_map(|(short, l)| {
            l.path_fs
                .is_none()
                .then_some(())
                .and(l.store)
                .map(|s| (short, s))
        })
        .unwrap();
    let image = library.path().join("card.img");
    build_card_with(&device, b"", folder.path(), &additions, &image, |_, _| {}).unwrap();
    // nothing was staged, linked or written into the folder: the same files, sizes and times
    assert_eq!(snapshot(folder.path()), before);
    assert_eq!(
        plusdrive_format::folder_selection(folder.path(), &card_layout(&device).unwrap()).unwrap(),
        ["modules/machine/old.dkm"],
        "the page reads the folder's selection to merge the plan's modules into it"
    );
    assert!(
        plusdrive_format::folder_selection(library.path(), &card_layout(&device).unwrap())
            .unwrap()
            .is_empty()
    );
    let view = ImageFile(
        Mutex::new(fs::File::open(&image).unwrap()),
        fs::metadata(&image).unwrap().len(),
    );
    let held = read_store(
        &view,
        store.first_sector,
        store.store_limit(),
        store.header_b(),
    )
    .unwrap()
    .unwrap();
    let mut paths: Vec<_> = held.entries.iter().map(|e| e.path.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            "digikit/system.dksp",
            "modules/machine/someone-pluck.dkm",
            "services/fx.dks",
            "services/kept.dks"
        ],
        "the folder's other store files stay on the card"
    );
    let bytes_of = |path: &str| {
        let entry = held.entries.iter().find(|e| e.path == path).unwrap();
        read_store_file(&view, store.first_sector, entry).unwrap()
    };
    // an addition replaces the folder's file at the same store path
    assert_eq!(bytes_of("services/fx.dks"), [1u8; 900]);
    assert_eq!(bytes_of("digikit/system.dksp"), [7u8; 3000]);
    let copy = |sector: u64| {
        let mut buf = [0u8; 512];
        view.read_at(sector * 512, &mut buf);
        decode_selection(&buf)
    };
    let selection =
        current_selection(copy(store.end_sector - 2), copy(store.end_sector - 1)).unwrap();
    assert_eq!(
        selection.paths,
        [
            "modules/machine/old.dkm",
            "modules/machine/someone-pluck.dkm"
        ]
    );
}

#[test]
fn a_new_workspace_made_with_a_plan_holds_its_files_on_the_card_and_is_set_up() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("library");
    fs::create_dir_all(library.join("dev")).unwrap();
    fs::write(library.join("dev/someone-pluck.dkm"), [2u8; 1300]).unwrap();
    // a device whose card is the store alone (no firmware is read to build it)
    let (device, store) = device_profile::Registry::load()
        .unwrap()
        .devices()
        .iter()
        .filter_map(|d| card_layout(&d.short).ok().map(|l| (d.short.clone(), l)))
        .find_map(|(short, l)| {
            l.path_fs
                .is_none()
                .then_some(())
                .and(l.store)
                .map(|s| (short, s))
        })
        .unwrap();
    let syx_id = patchkit_firmware::devdata::all()
        .iter()
        .find(|d| d.short == device)
        .unwrap()
        .syx_id;
    let firmware = dir.path().join("firmware.syx");
    fs::write(&firmware, [0xf0, 0, 0, 0, syx_id, 0xf7]).unwrap();
    let mut input: Create = serde_json::from_value(serde_json::json!({
        "destination": dir.path().join("New"),
        "name": "New",
        "firmware": firmware,
        "runtime": false,
        "dsp": false,
        "prepared": {
            "files": [
                { "path": "digikit/system.dksp", "from": { "kind": "package" } },
                { "path": "modules/machine/someone-pluck.dkm", "from": { "kind": "library", "device": "dev", "file": "someone-pluck.dkm" } },
            ],
            "selection": ["modules/machine/someone-pluck.dkm"],
            "setUp": true,
        },
    }))
    .unwrap();
    input.prepare(&library, || Ok(vec![7; 3000])).unwrap();
    let card = crate::workspace::bundle::tests::Card::new("", &[1]);
    let made = create(&card, input).unwrap();
    let emulator = made.document.emulator().unwrap();
    assert!(
        serde_json::to_value(&made.document).unwrap()["emulator"]["card"]["setUp"]
            .as_bool()
            .unwrap()
    );
    let image = made
        .root
        .join(format!("card/base/{}.img", emulator.base_sha256().unwrap()));
    let view = ImageFile(
        Mutex::new(fs::File::open(&image).unwrap()),
        fs::metadata(&image).unwrap().len(),
    );
    let held = read_store(
        &view,
        store.first_sector,
        store.store_limit(),
        store.header_b(),
    )
    .unwrap()
    .unwrap();
    let mut paths: Vec<_> = held.entries.iter().map(|e| e.path.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        ["digikit/system.dksp", "modules/machine/someone-pluck.dkm"]
    );
    // a plan of the package alone installs no defaults: the card is not set up, so defaults ticked later are installed after a boot
    let package_only: Create = serde_json::from_value(serde_json::json!({
        "destination": dir.path().join("Package"), "name": "Package", "firmware": firmware,
        "runtime": false, "dsp": false,
        "prepared": {
            "files": [{ "path": "digikit/system.dksp", "from": { "kind": "package" } }],
            "selection": [], "setUp": false,
        },
    }))
    .unwrap();
    let mut package_only = package_only;
    package_only
        .prepare(&library, || Ok(vec![7; 3000]))
        .unwrap();
    let package_only = create(&card, package_only).unwrap();
    assert!(
        serde_json::to_value(&package_only.document).unwrap()["emulator"]["card"]
            .get("setUp")
            .is_none()
    );
    // a card with no plan is not set up
    let bare: Create = serde_json::from_value(serde_json::json!({
        "destination": dir.path().join("Bare"), "name": "Bare", "firmware": firmware,
        "runtime": false, "dsp": false,
    }))
    .unwrap();
    let bare = create(&card, bare).unwrap();
    assert!(
        serde_json::to_value(&bare.document).unwrap()["emulator"]["card"]
            .get("setUp")
            .is_none()
    );
}
