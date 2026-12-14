use super::*;
use digi_control::cards::build_card;
use emmc_card::RandomAccessRead;
use plusdrive_format::{
    card_layout, current_selection, decode_selection, read_store, read_store_file,
};
use std::{
    io::{Read, Seek, SeekFrom},
    sync::Mutex,
};

fn prepared(files: &[(&str, &[u8])]) -> Prepared {
    Prepared(
        files
            .iter()
            .map(|(name, bytes)| PreparedFile {
                name: (*name).into(),
                bytes: bytes.to_vec(),
            })
            .collect(),
    )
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

#[test]
fn staging_adds_the_files_beside_the_folder_and_leaves_the_folder_alone() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("digikit")).unwrap();
    fs::write(folder.path().join("kick.wav"), b"samples").unwrap();
    fs::write(folder.path().join("digikit/selection.txt"), b"old\n").unwrap();
    let staged = prepared(&[
        ("digikit/digikit/system.dksp", b"package"),
        ("digikit/selection.txt", b"modules/a.dkm\n"),
    ])
    .stage(folder.path())
    .unwrap();
    let at = |name: &str| fs::read(staged.path().join(name)).unwrap();
    assert_eq!(at("kick.wav"), b"samples");
    assert_eq!(at("digikit/digikit/system.dksp"), b"package");
    // a linked file is replaced, not written through
    assert_eq!(at("digikit/selection.txt"), b"modules/a.dkm\n");
    assert_eq!(
        fs::read(folder.path().join("digikit/selection.txt")).unwrap(),
        b"old\n"
    );
    assert!(!folder.path().join("digikit/digikit").exists());
}

#[test]
fn a_prepared_file_stays_inside_the_store_folder() {
    let folder = tempfile::tempdir().unwrap();
    for name in [
        "kick.wav",
        "../digikit/x",
        "/digikit/x",
        "digikit/../x",
        "digikit",
    ] {
        assert!(
            prepared(&[(name, b"x")]).stage(folder.path()).is_err(),
            "{name}"
        );
    }
}

#[test]
fn a_card_built_from_the_staged_folder_holds_the_files_and_the_selection() {
    let folder = tempfile::tempdir().unwrap();
    let files: [(&str, &[u8]); 4] = [
        ("digikit/digikit/system.dksp", &[7; 3000]),
        ("digikit/services/fx.dks", &[1; 900]),
        ("digikit/modules/machine/someone-pluck.dkm", &[2; 1300]),
        (
            "digikit/selection.txt",
            b"modules/machine/someone-pluck.dkm\n",
        ),
    ];
    let staged = prepared(&files).stage(folder.path()).unwrap();
    let image = folder.path().join("card.img");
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
    build_card(&device, b"", staged.path(), &image, |_, _| {}).unwrap();
    let file = fs::File::open(&image).unwrap();
    let view = ImageFile(Mutex::new(file), fs::metadata(&image).unwrap().len());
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
            "services/fx.dks"
        ]
    );
    for entry in &held.entries {
        let bytes = read_store_file(&view, store.first_sector, entry).unwrap();
        let (_, sent) = files
            .iter()
            .find(|(name, _)| *name == format!("digikit/{}", entry.path))
            .unwrap();
        assert_eq!(&bytes, sent, "{}", entry.path);
    }
    let copy = |sector: u64| {
        let mut buf = [0u8; 512];
        view.read_at(sector * 512, &mut buf);
        decode_selection(&buf)
    };
    let selection =
        current_selection(copy(store.end_sector - 2), copy(store.end_sector - 1)).unwrap();
    assert_eq!(selection.paths, ["modules/machine/someone-pluck.dkm"]);
}
