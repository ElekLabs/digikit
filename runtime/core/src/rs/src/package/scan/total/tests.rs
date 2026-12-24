use super::{count_modules, Folders};
use std::string::String;
use std::vec::Vec;

/// A store as its full paths: a file has data; a path that ends in `/` is an empty file.
struct Store {
    paths: Vec<String>,
    unreadable: Option<&'static str>,
}

impl Folders for Store {
    fn list(&mut self, dir: &[u8], each: &mut dyn FnMut(&[u8], bool, u32)) -> bool {
        let prefix = std::format!("{}/", core::str::from_utf8(dir).unwrap());
        let mut seen: Vec<&str> = Vec::new();
        for path in &self.paths {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            let (name, folder) = match rest.split_once('/') {
                Some((name, below)) if !below.is_empty() => (name, true),
                Some((name, _)) => (name, false),
                None => (rest, false),
            };
            if !seen.contains(&name) {
                seen.push(name);
                each(name.as_bytes(), folder, u32::from(!path.ends_with('/')));
            }
        }
        self.unreadable.is_none_or(|u| u.as_bytes() != dir)
    }
}

fn store(paths: &[&str]) -> Store {
    Store {
        paths: paths.iter().map(|&p| p.into()).collect(),
        unreadable: None,
    }
}

#[test]
fn it_counts_past_what_a_scan_holds_and_through_folders() {
    let mut s = store(&["modules/notes.txt", "modules/empty.dkm/", "samples/a.dkm"]);
    s.paths
        .extend((0..150).map(|i| std::format!("modules/{i}.dkm")));
    s.paths.push("modules/more/deep/x.DKM".into());
    assert_eq!(count_modules(&mut s), Some(151));
}

#[test]
fn a_path_too_long_for_a_row_is_not_counted() {
    let long = std::format!("modules/{}.dkm", "x".repeat(60));
    assert_eq!(
        count_modules(&mut store(&[&long, "modules/a.dkm"])),
        Some(1)
    );
}

#[test]
fn a_folder_that_cannot_be_read_gives_no_number() {
    let mut s = store(&["modules/a.dkm", "modules/sub/b.dkm"]);
    s.unreadable = Some("modules/sub");
    assert_eq!(count_modules(&mut s), None);
}
