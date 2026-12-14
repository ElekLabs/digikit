//! Publishing objects: add them to the `objects` branch, never changing a file that is there.
use super::{BRANCH, Store, branch_path, git};
use crate::dko::{Provenance, provenance_path};
use crate::error::*;
use std::path::{Path, PathBuf};

/// What a publish found for one object.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Not on the branch: added by this publish.
    New,
    /// Already on the branch with the same bytes.
    Present,
}

impl Store {
    /// Add `objects` (object files with their sidecars beside them) to the branch of the remote as one new commit on top of the
    /// branch's head. A file already there with other bytes is an error and nothing is added. With `push` false nothing is written
    /// (a dry run). Returns the outcome per object.
    pub fn publish(&self, objects: &[PathBuf], push: bool) -> Result<Vec<(PathBuf, Outcome)>> {
        let spec = format!("+{BRANCH}:{}", self.tracking_ref());
        let fetch = git(&self.top, &["fetch", "--quiet", &self.remote, &spec])?;
        let parent = rev(&self.top, &self.tracking_ref());
        if !fetch.status.success() && parent.is_some() {
            return Err(err!(
                "fetch {} {BRANCH}: {}",
                self.remote,
                String::from_utf8_lossy(&fetch.stderr).trim()
            ));
        }
        let mut result = vec![];
        let mut adds: Vec<(String, String)> = vec![];
        for obj in objects {
            let hash = Provenance::read(obj)
                .ok_or_else(|| err!("{}: no readable provenance sidecar", obj.display()))?
                .source_sha256;
            let side = provenance_path(obj)
                .ok_or_else(|| err!("{}: not an object file", obj.display()))?;
            let mut state = Outcome::Present;
            for f in [obj.as_path(), side.as_path()] {
                let name = f.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                let path = branch_path(&hash, name);
                let bytes = std::fs::read(f).map_err(|e| err!("{}: {e}", f.display()))?;
                let blob = hash_object(&self.top, &bytes, push)?;
                match parent.as_deref().and_then(|p| blob_at(&self.top, p, &path)) {
                    Some(old) if old == blob => {}
                    Some(_) => {
                        return Err(err!(
                            "{path}: already on the {BRANCH} branch with other bytes; the store only adds"
                        ));
                    }
                    None => {
                        state = Outcome::New;
                        adds.push((path, blob));
                    }
                }
            }
            result.push((obj.clone(), state));
        }
        if !push || adds.is_empty() {
            return Ok(result);
        }
        let index = tempfile::tempdir().map_err(|e| err!("{e}"))?;
        let idx = index.path().join("index");
        let run = |args: &[&str]| -> Result<String> {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&self.top)
                .env("GIT_INDEX_FILE", &idx)
                .env("GIT_AUTHOR_NAME", "digikit objects")
                .env("GIT_AUTHOR_EMAIL", "objects@digikit.invalid")
                .env("GIT_COMMITTER_NAME", "digikit objects")
                .env("GIT_COMMITTER_EMAIL", "objects@digikit.invalid")
                .args(args)
                .output()
                .map_err(|e| err!("git: {e}"))?;
            if !out.status.success() {
                return Err(err!(
                    "git {}: {}",
                    args.join(" "),
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        };
        if let Some(p) = &parent {
            run(&["read-tree", p])?;
        }
        for (path, blob) in &adds {
            run(&[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("100644,{blob},{path}"),
            ])?;
        }
        let tree = run(&["write-tree"])?;
        let message = format!("objects: add {} file(s)", adds.len());
        let mut commit = vec!["commit-tree", &tree, "-m", &message];
        if let Some(p) = &parent {
            commit.extend(["-p", p]);
        }
        let commit = run(&commit)?;
        // no force: a branch that moved since the fetch makes the push fail, and the caller publishes again
        let dest = format!("{commit}:refs/heads/{BRANCH}");
        let out = git(&self.top, &["push", "--quiet", &self.remote, &dest])?;
        if !out.status.success() {
            return Err(err!(
                "push: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(result)
    }
}

fn rev(top: &Path, name: &str) -> Option<String> {
    let out = git(
        top,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{name}^{{commit}}"),
        ],
    )
    .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn blob_at(top: &Path, commit: &str, path: &str) -> Option<String> {
    let out = git(
        top,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{commit}:{path}"),
        ],
    )
    .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The blob id of `bytes`; written to the repository when `write`.
fn hash_object(top: &Path, bytes: &[u8], write: bool) -> Result<String> {
    use std::io::Write;
    let mut cmd = std::process::Command::new("git");
    cmd.arg("-C").arg(top).args(["hash-object", "--stdin"]);
    if write {
        cmd.arg("-w");
    }
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| err!("git hash-object: {e}"))?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(bytes)
        .map_err(|e| err!("git hash-object: {e}"))?;
    let out = child
        .wait_with_output()
        .map_err(|e| err!("git hash-object: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `patchkit objects publish [--push] [--remote NAME] OBJECT...`: the dry run lists what would be added.
pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let mut push = false;
    let mut remote = std::env::var(super::REMOTE_VAR).unwrap_or_else(|_| "origin".into());
    let mut files = vec![];
    let mut it = args.iter();
    if it.next().map(String::as_str) != Some("publish") {
        return Err(err!(
            "usage: patchkit objects publish [--push] [--remote NAME] OBJECT.dko.json..."
        ));
    }
    while let Some(a) = it.next() {
        match a.as_str() {
            "--push" => push = true,
            "--remote" => {
                remote = it
                    .next()
                    .ok_or_else(|| err!("--remote needs a name"))?
                    .clone()
            }
            f => files.push(PathBuf::from(f)),
        }
    }
    let store = Store::open(root, &remote)
        .ok_or_else(|| err!("{}: not in a git repository", root.display()))?;
    for (f, o) in store.publish(&files, push)? {
        println!(
            "{} {}",
            if push { "published" } else { "would publish" },
            f.display()
        );
        if o == Outcome::Present {
            println!("  (already on the branch)");
        }
    }
    Ok(())
}
