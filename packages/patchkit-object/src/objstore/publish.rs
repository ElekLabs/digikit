//! Publishing objects: add them to the `objects` branch, never changing a file that is there.
use super::{BRANCH, Store, branch_path, git};
use crate::dko::{Origin, Provenance, names_path, provenance_path};
use crate::error::*;
use crate::objstore::index::Index;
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
        self.publish_at(objects, None, push)
    }

    /// [`Store::publish`], and with `index` that index (`objects/index/<commit>.json`) in the same commit of the branch. An index already
    /// there with the same text is left; with other text it is an error (the store only adds).
    pub fn publish_at(
        &self,
        objects: &[PathBuf],
        index: Option<&Index>,
        push: bool,
    ) -> Result<Vec<(PathBuf, Outcome)>> {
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
            // the file must be the build of the hash it is published under, never an old file beside a new sidecar
            let held = std::fs::read(obj).map_err(|e| err!("{}: {e}", obj.display()))?;
            if !Origin::holds(obj, &held, &hash) {
                return Err(err!(
                    "{}: not published: wanted the object of sources {hash}, found {}",
                    obj.display(),
                    Origin::describe(obj)
                ));
            }
            let mut state = Outcome::Present;
            // the names sidecar of a canonical Rust object goes with it
            let names = names_path(obj).filter(|p| p.is_file());
            for f in [obj.as_path(), side.as_path()]
                .into_iter()
                .chain(names.as_deref())
            {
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
        if let Some(index) = index {
            let path = super::index::index_path(&index.commit);
            let text = index.to_text()?;
            let blob = hash_object(&self.top, text.as_bytes(), push)?;
            match parent.as_deref().and_then(|p| blob_at(&self.top, p, &path)) {
                Some(old) if old == blob => {}
                Some(_) => {
                    return Err(err!(
                        "{path}: already on the {BRANCH} branch with other text; the store only adds"
                    ));
                }
                None => adds.push((path, blob)),
            }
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
pub(super) fn hash_object(top: &Path, bytes: &[u8], write: bool) -> Result<String> {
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

/// `patchkit objects publish [--push] [--remote NAME] [--index COMMIT] [OBJECT...]`: the dry run lists what would be added. Without objects:
/// every built core object of the working tree (an object file with its sidecar beside it). `--index COMMIT` adds the index of COMMIT.
/// `patchkit objects fetch [OBJECT...]`: makes each object file equal to the store's build of its key (the sidecar a local build wrote, else the
/// index of the merge base with the remote's main; without arguments every object of that index), for a reader that opens the files itself.
/// `patchkit objects index [REV]`: prints the index that stands for REV (default: the merge base with the remote's main), as published.
/// `patchkit objects keys OBJECT...`: prints `{path: key}` through the one key rule (the hash of the sources now, else the attested key,
/// else the merge base's index), nothing adopted; fails on the first object with no key.
/// `patchkit objects plan`: `build` when no published index stands for HEAD (a file that can change an object differs since the nearest one),
/// else `copy <commit>`: the index of that commit stands, and `objects index-copy` publishes it for HEAD.
/// `patchkit objects index-copy [--push] COMMIT`: publish the index that stands for COMMIT as the index of COMMIT (it built no object).
pub fn run(root: &Path, args: &[String], keys: &dyn crate::keys::Keys) -> Result<()> {
    let mut push = false;
    let mut remote = std::env::var(super::REMOTE_VAR).unwrap_or_else(|_| "origin".into());
    let mut files = vec![];
    let mut index_commit = None;
    let mut it = args.iter();
    let verb = it.next().map(String::as_str);
    if !matches!(
        verb,
        Some("publish" | "fetch" | "index" | "plan" | "index-copy" | "keys")
    ) {
        return Err(err!(
            "usage: patchkit objects publish [--push] [--remote NAME] [--index COMMIT] [OBJECT.dko.json...] | fetch [OBJECT.dko.json...] | index [REV] | keys OBJECT.dko.json... | plan | index-copy [--push] COMMIT"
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
            "--index" => {
                index_commit = Some(
                    it.next()
                        .ok_or_else(|| err!("--index needs a commit"))?
                        .clone(),
                )
            }
            f => files.push(PathBuf::from(f)),
        }
    }
    let store = Store::open(root, &remote)
        .ok_or_else(|| err!("{}: not in a git repository", root.display()))?;
    match verb {
        Some("plan") => {
            match store.index_at("HEAD") {
                Ok(i) => println!("copy {}", i.commit),
                // any failure to find a standing index builds: never a key that could be wrong
                Err(e) => {
                    eprintln!("objects plan: {e}");
                    println!("build")
                }
            }
            return Ok(());
        }
        Some("index-copy") => {
            let rev = files
                .first()
                .ok_or_else(|| err!("index-copy needs the commit"))?
                .to_string_lossy()
                .into_owned();
            let commit = store
                .lines(&["rev-parse", "--verify", &format!("{rev}^{{commit}}")])?
                .into_iter()
                .next()
                .unwrap_or(rev);
            let mut index = store.index_at(&commit)?;
            index.commit = commit.clone();
            store.publish_at(&[], Some(&index), push)?;
            println!(
                "{} the index of {commit} ({} objects)",
                if push { "published" } else { "would publish" },
                index.objects.len()
            );
            return Ok(());
        }
        Some("keys") => {
            let mut m = serde_json::Map::new();
            for f in &files {
                let rel = store
                    .rel_path(f)
                    .ok_or_else(|| err!("{}: not in the repository", f.display()))?;
                m.insert(rel, store.peek_key(f, keys)?.into());
            }
            println!("{}", serde_json::Value::Object(m));
            return Ok(());
        }
        Some("index") => {
            let rev = files.first().map(|f| f.to_string_lossy().into_owned());
            let index = match rev {
                Some(r) => store.index_at(&r)?,
                None => store.base_index()?,
            };
            print!("{}", index.to_text()?);
            return Ok(());
        }
        Some("fetch") => {
            if files.is_empty() {
                // every core object: the ones built here, and the ones the index of the merge base names (it may be missing while the
                // objects of this tree are all built here: said, not hidden)
                files = store.built_objects();
                match store.base_index() {
                    Ok(index) => {
                        for p in index.objects.keys() {
                            let f = store.top.join(p);
                            if !files.contains(&f) {
                                files.push(f);
                            }
                        }
                    }
                    Err(e) if files.is_empty() => return Err(e),
                    Err(e) => eprintln!("patchkit: {e}; fetching the objects built here only"),
                }
            }
            for f in &files {
                store.object_text_with(f, keys)?;
            }
            println!("{} object(s) in the tree", files.len());
            return Ok(());
        }
        _ => {}
    }
    if files.is_empty() {
        files = store.built_objects();
    }
    let index = index_commit
        .map(|c| {
            let commit = store
                .lines(&["rev-parse", "--verify", &format!("{c}^{{commit}}")])?
                .into_iter()
                .next()
                .unwrap_or(c);
            store.index_of_built(&commit, &files)
        })
        .transpose()?;
    for (f, o) in store.publish_at(&files, index.as_ref(), push)? {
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
