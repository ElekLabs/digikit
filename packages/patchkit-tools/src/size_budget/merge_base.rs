//! The merge base with main: the budget as it was there, and the objects as they were there (the objects store), for the symbols that
//! grew.

use super::baseline::{Baseline, PATH};
use super::items::Item;
use super::symbols::Symbols;
use patchkit::objstore::index::Index;
use patchkit::objstore::{BRANCH, FOLDER, Store};
use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct MergeBase {
    root: PathBuf,
    pub commit: String,
    /// The objects index that stands for the commit, read once.
    index: OnceCell<Result<Index, String>>,
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("git {}: {}", args.join(" "), err.trim()));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("git {}: {e}", args.join(" ")))
}

impl MergeBase {
    pub fn find(root: &Path) -> Result<MergeBase, String> {
        let commit = git(root, &["merge-base", "HEAD", "origin/main"])?;
        Ok(MergeBase {
            root: root.to_path_buf(),
            commit: commit.trim().into(),
            index: OnceCell::new(),
        })
    }

    /// The budget at the merge base; None when it had none.
    pub fn baseline(&self) -> Result<Option<Baseline>, String> {
        let spec = format!("{}:{PATH}", self.commit);
        if git(&self.root, &["cat-file", "-e", &spec]).is_err() {
            return Ok(None);
        }
        Baseline::parse(&git(&self.root, &["show", &spec])?).map(Some)
    }

    fn index(&self) -> Result<&Index, String> {
        let read = || {
            let store = Store::open(&self.root, "origin").ok_or("not a git checkout")?;
            let index = store.index_at(&self.commit).map_err(|e| e.to_string())?;
            let spec = format!("+{BRANCH}:refs/remotes/origin/{BRANCH}");
            // offline, what an earlier fetch left still answers
            let _ = git(&self.root, &["fetch", "--quiet", "origin", &spec]);
            Ok(index)
        };
        self.index.get_or_init(read).as_ref().map_err(Clone::clone)
    }

    /// The symbols of `item` as main had them: the same objects, from the objects store.
    pub fn symbols(&self, item: &Item) -> Result<Symbols, String> {
        let index = self.index()?;
        let mut out = Symbols::default();
        for path in &item.objects {
            // an object that main did not have is all growth
            let Some(entry) = index.objects.get(path) else {
                continue;
            };
            let text = git(&self.root, &["cat-file", "blob", &entry.object_blob])?;
            let file = path.rsplit('/').next().unwrap_or(path);
            let names = file.replace(".dko.json", ".dko.names.json");
            let names = format!(
                "refs/remotes/origin/{BRANCH}:{FOLDER}/{}/{names}",
                entry.source_sha256
            );
            let names = git(&self.root, &["show", &names]).ok();
            out.add(&text, names.as_deref(), file, item.sections)?;
        }
        Ok(out)
    }
}
