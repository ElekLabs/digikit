use super::{Folders, Next, Step, Walk};
use std::string::String;
use std::vec::Vec;

/// A store as its full paths: a file has data; a path that ends in `/` is an empty file. Each entry costs a card read.
struct Store {
    paths: Vec<String>,
    unreadable: Option<&'static str>,
    /// The entries of the folder that is open, the next one last.
    open: Vec<(String, bool, u32)>,
    broken: bool,
    read: bool,
    name: String,
    opened: Vec<String>,
    reads: u32,
}

impl Folders for Store {
    fn open(&mut self, dir: &[u8]) -> bool {
        let dir = core::str::from_utf8(dir).unwrap();
        self.opened.push(dir.into());
        self.broken = self.unreadable == Some(dir);
        self.open.clear();
        let prefix = std::format!("{dir}/");
        for path in &self.paths {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            let (name, folder) = match rest.split_once('/') {
                Some((name, below)) if !below.is_empty() => (name, true),
                Some((name, _)) => (name, false),
                None => (rest, false),
            };
            if !self.open.iter().any(|e| e.0 == name) {
                let size = u32::from(!path.ends_with('/'));
                self.open.insert(0, (name.into(), folder, size));
            }
        }
        true
    }

    fn next(&mut self) -> Next<'_> {
        if !core::mem::replace(&mut self.read, true) {
            self.reads += 1;
            return Next::Read;
        }
        self.read = false;
        if self.broken {
            return Next::Failed;
        }
        let Some((name, folder, size)) = self.open.pop() else {
            return Next::End;
        };
        self.name = name;
        Next::Entry {
            name: self.name.as_bytes(),
            folder,
            size,
        }
    }
}

fn store(paths: &[&str]) -> Store {
    Store {
        paths: paths.iter().map(|&p| p.into()).collect(),
        unreadable: None,
        open: Vec::new(),
        broken: false,
        read: false,
        name: String::new(),
        opened: Vec::new(),
        reads: 0,
    }
}

/// The count, taken `reads` card reads at a time, and the number of steps it took.
fn count(store: &mut Store, reads: u32) -> (Step, u32) {
    let mut walk = Walk::new();
    walk.start();
    for steps in 1..10_000 {
        let step = walk.step(store, reads);
        if step != Step::More {
            return (step, steps);
        }
    }
    panic!("the walk does not end");
}

#[test]
fn it_counts_past_what_a_scan_holds_and_through_folders() {
    let mut s = store(&["modules/notes.txt", "modules/empty.dkm/", "samples/a.dkm"]);
    s.paths
        .extend((0..150).map(|i| std::format!("modules/{i}.dkm")));
    s.paths.push("modules/more/deep/x.DKM".into());
    assert_eq!(count(&mut s, 1000).0, Step::Done(151));
}

#[test]
fn a_step_ends_at_its_reads_and_the_next_goes_on_where_it_was() {
    let mut s = store(&["modules/a.dkm", "modules/sub/b.dkm", "modules/sub/c.dkm"]);
    let (step, steps) = count(&mut s, 2);
    assert_eq!(step, Step::Done(3));
    assert!(steps > 2, "{steps}");
    assert_eq!(steps, s.reads / 2 + 1);
    assert_eq!(s.opened, ["modules", "modules/sub"], "each folder once");
}

#[test]
fn a_path_too_long_for_a_row_is_not_counted() {
    let long = std::format!("modules/{}.dkm", "x".repeat(60));
    let mut s = store(&[&long, "modules/a.dkm"]);
    assert_eq!(count(&mut s, 1000).0, Step::Done(1));
}

#[test]
fn a_folder_that_cannot_be_read_gives_no_number() {
    let mut s = store(&["modules/a.dkm", "modules/sub/b.dkm"]);
    s.unreadable = Some("modules/sub");
    assert_eq!(count(&mut s, 1000).0, Step::Failed);
}
