//! The objects index: which object (key and bytes) every core object of one main commit is.
//!
//! The sidecars (`x.dko.prov.json`) are not committed: they are derived from the sources, so a merge of two branches that both changed a
//! shared source has no right textual answer. Main's CI publishes, after it builds the objects of a commit, one index of that commit to
//! the `objects` branch: `objects/index/<commit>.json`, the object path of every core object with its `source_sha256`, flags and the git
//! blob id of the object text. A reader without the toolchain takes the index of the merge base of its checkout with `origin/main`.
//!
//! The decision (which index may stand for a commit) is [`pick`], pure. It never answers with a key that could belong to other sources:
//! an index of an older commit stands only when no path that can change an object differs between that commit and the one asked for.
use super::{BRANCH, FOLDER, Store, git};
use crate::dko::Provenance;
use crate::error::*;
use crate::keys::Keys;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How many commits of main's first-parent line a reader looks back for an index.
pub const WALK_LIMIT: usize = 40;

/// The object a core object path names at one commit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub source_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cflags: Option<String>,
    /// The git blob id of the object file's text.
    pub object_blob: String,
}

/// The index of one commit: repository-relative object path (`runtime/core/build/x.dko.json`) to its entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Index {
    pub commit: String,
    pub objects: BTreeMap<String, Entry>,
}

impl Index {
    /// The text published: sorted keys, one trailing newline.
    pub fn to_text(&self) -> Result<String> {
        serde_json::to_string_pretty(self)
            .map(|t| t + "\n")
            .map_err(|e| err!("index of {}: {e}", self.commit))
    }
}

/// The path of the index of `commit` on the branch.
pub fn index_path(commit: &str) -> String {
    format!("{FOLDER}/index/{commit}.json")
}

/// The directories no object build reaches: a change under one never changes an object. Documents, the apps, the tests, CI files and the Nx
/// tooling never reach a compiler. Of the packages, only the ones outside the closure of what the build reads: patchkit and its path
/// dependencies (transitively, among them `packages/emulator/{coldfire,sharc-rt,loader,card,machine,periph}`), the path dependencies of the
/// core crates and the sources a core module manifest names. patchkit-build's guard test computes that closure and fails when an entry here
/// lies in it. An entry is added only after that check; when unsure, leave it out (a path not listed here may change an object).
pub const NEVER_AFFECT: &[&str] = &[
    ".gitignore",
    ".gitattributes",
    "docs/",
    "apps/",
    "tests/",
    ".github/",
    "modules/",
    "tools/nx/",
    "tools/lint/",
    "tools/devtools/",
    // the emulator crates the build does not link (the daemon, the engines, the SHARC cores, the coupled run, the tests)
    "packages/emulator/boot/",
    "packages/emulator/bootstrap/",
    "packages/emulator/control/",
    "packages/emulator/coupled/",
    "packages/emulator/device-profile/",
    "packages/emulator/dynlib/",
    "packages/emulator/engine/",
    "packages/emulator/live/",
    "packages/emulator/plusdrive/",
    "packages/emulator/sharc/",
    "packages/emulator/sharc-core-lib/",
    "packages/emulator/sharc-fast-cl/",
    "packages/emulator/sharc-fast-wasm/",
    "packages/emulator/sharc-gen/",
    "packages/emulator/sharc-peer/",
    "packages/emulator/sharc-stats/",
    "packages/emulator/tests/",
    "packages/emulator/wasm-core/",
    // the TypeScript packages (no Cargo.toml, so no path dependency of any crate); not `packages/wire`: a module build runs its generator
    "packages/control-client/",
    "packages/dk-session/",
    "packages/error-text/",
    "packages/module-ui/",
    "packages/runtime-abi/",
    "packages/sdkdocs/",
    "packages/sharc-rig-kit/",
    "packages/signal/",
    "packages/target/",
    "packages/test-support/",
    "packages/workbench-core/",
];

/// Whether `path` lies in the tests folder of a runtime or service project: a folder `tests` that is not below a `src/`. It holds device,
/// host and integration tests, which no object build reads (patchkit-build's guard test checks that). A `tests` folder below `src/` is part
/// of a crate's sources and does not match.
pub fn in_project_tests(path: &str) -> bool {
    let Some((folders, _file)) = path.rsplit_once('/') else {
        return false;
    };
    let mut folders = folders.split('/');
    matches!(folders.next(), Some("runtime" | "services"))
        && folders.find(|f| matches!(*f, "src" | "tests")) == Some("tests")
}

/// Whether a change to `path` can change a core object: every path may, but the ones that cannot (see [`NEVER_AFFECT`] and
/// [`in_project_tests`]).
/// A file named `*.dko.*` is object build output (the object, its sidecar, origin note, names, and the temporary file of an atomic write
/// of any of them), never a source.
pub fn affects_objects(path: &str) -> bool {
    if path.rsplit('/').next().is_some_and(|f| f.contains(".dko.")) {
        return false;
    }
    // the CI build script decides what is built, so a change of it can change every object
    path == "tools/nx/ci-objects.mjs"
        || !(path.ends_with(".md")
            || in_project_tests(path)
            || NEVER_AFFECT.iter().any(|p| path.starts_with(p)))
}

/// The index that stands for `commits[0]` (first-parent history, newest first). `index_of(c)` is the published index of `c`, if any;
/// `changed_between(c, commits[0])` lists the paths that differ. An index of the commit itself stands. The nearest older index stands only
/// when none of the paths between can change an object; otherwise, and when none is found within `limit`, this fails and says what to do.
pub fn pick(
    commits: &[String],
    mut index_of: impl FnMut(&str) -> Result<Option<Index>>,
    mut changed_between: impl FnMut(&str, &str) -> Result<Vec<String>>,
    limit: usize,
) -> Result<Index> {
    let first = commits
        .first()
        .ok_or_else(|| err!("no commit to find an objects index for"))?;
    for (i, c) in commits.iter().enumerate().take(limit + 1) {
        let Some(index) = index_of(c)? else { continue };
        if i == 0 {
            return Ok(index);
        }
        let hot: Vec<String> = changed_between(c, first)?
            .into_iter()
            .filter(|p| affects_objects(p))
            .collect();
        if hot.is_empty() {
            return Ok(index);
        }
        return Err(err!(
            "no objects index for {first}; the nearest older one is {c}, but {} file(s) that can change an object differ since ({}): wait for the `objects-publish` job of main for {first}, or build the objects locally (m68k toolchain)",
            hot.len(),
            hot.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    Err(err!(
        "no objects index for {first} or the {limit} main commits before it on the `{BRANCH}` branch: wait for `objects-publish` on main (or run it), `git fetch origin {BRANCH}`, or build the objects locally (m68k toolchain)"
    ))
}

impl Store {
    /// The repository-relative path of `object` with `/`, when it lies in the repository.
    pub(super) fn rel_path(&self, object: &Path) -> Option<String> {
        let abs = crate::keys::resolve(object)?;
        let canon = |p: &Path| p.canonicalize().ok();
        let top = canon(&self.top).unwrap_or_else(|| self.top.clone());
        let rel = abs.strip_prefix(&top).ok()?;
        Some(rel.to_string_lossy().replace('\\', "/"))
    }

    /// Whether `object` is a core object: a build output of a module under `runtime/` or `services/`.
    pub fn is_core_object(&self, object: &Path) -> bool {
        self.rel_path(object).is_some_and(|r| {
            (r.starts_with("runtime/") || r.starts_with("services/")) && r.contains("/build/")
        })
    }

    fn index_cache_file(&self, commit: &str) -> PathBuf {
        self.top.join("out/cache").join(index_path(commit))
    }

    /// The index published for `commit` exactly; None when the branch holds none.
    fn published_index(&self, commit: &str) -> Result<Option<Index>> {
        let cache = self.index_cache_file(commit);
        let text = match std::fs::read_to_string(&cache) {
            Ok(t) => t,
            Err(_) => match self.show_path(&index_path(commit)) {
                Ok(t) => {
                    let _ = super::write_atomic(&cache, &t);
                    t
                }
                Err(_) => return Ok(None),
            },
        };
        let index: Index = serde_json::from_str(&text)
            .map_err(|e| err!("{}: index of {commit}: {e}", cache.display()))?;
        if index.commit != commit {
            return Err(err!(
                "the index published as {commit} names commit {}",
                index.commit
            ));
        }
        Ok(Some(index))
    }

    pub(super) fn lines(&self, args: &[&str]) -> Result<Vec<String>> {
        let out = git(&self.top, args)?;
        if !out.status.success() {
            return Err(err!(
                "git {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect())
    }

    /// The index that stands for `rev`: its own, else that of the nearest of the main commits it contains (see [`pick`]). Cached beside the
    /// objects. The search follows main's first parents, not those of `rev`: a lane that has merged main holds main's commits behind second
    /// parents.
    pub fn index_at(&self, rev: &str) -> Result<Index> {
        let commit = format!("{rev}^{{commit}}");
        let own = self.lines(&["rev-parse", "--verify", &commit])?.remove(0);
        // no history needed: a shallow checkout of a published commit has no main to search
        if let Some(index) = self.published_index(&own)? {
            return Ok(index);
        }
        let main = format!("refs/remotes/{}/main", self.remote);
        // main's line above what `rev` contains: the parent of its oldest commit is the newest one `rev` contains
        let not_own = format!("^{own}");
        let above = self
            .lines(&["rev-list", "--first-parent", &main, &not_own, "--"])
            .map_err(|e| err!("{e}; `git fetch {} main` first", self.remote))?;
        let from = above.last().map_or(main, |oldest| format!("{oldest}^1"));
        let n = format!("-n{}", WALK_LIMIT + 1);
        let mut commits = self.lines(&["rev-list", "--first-parent", &n, &from, "--"])?;
        commits.retain(|c| *c != own);
        commits.insert(0, own);
        pick(
            &commits,
            |c| self.published_index(c),
            |a, b| self.lines(&["diff", "--name-only", a, b, "--"]),
            WALK_LIMIT,
        )
    }

    /// The index of the merge base of this checkout with `<remote>/main`: what a reader without the toolchain takes its keys from.
    pub fn base_index(&self) -> Result<Index> {
        static MEMO: Mutex<BTreeMap<(PathBuf, String), Index>> = Mutex::new(BTreeMap::new());
        let memo_key = (self.top.clone(), self.remote.clone());
        if let Some(i) = MEMO
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&memo_key)
        {
            return Ok(i.clone());
        }
        // the commit itself has an index when it is main's own (a push build, Pages, a shallow checkout of a published commit): no history needed
        let head = self
            .lines(&["rev-parse", "--verify", "-q", "HEAD"])
            .ok()
            .and_then(|l| l.into_iter().next());
        if let Some(own) = head
            .as_deref()
            .map(|h| self.published_index(h))
            .transpose()?
            .flatten()
        {
            MEMO.lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(memo_key, own.clone());
            return Ok(own);
        }
        let main = format!("refs/remotes/{}/main", self.remote);
        let shallow = self
            .lines(&["rev-parse", "--is-shallow-repository"])
            .map(|l| l.first().is_some_and(|s| s == "true"))
            .unwrap_or(false);
        let base = self
            .lines(&["merge-base", "HEAD", &main])
            .map_err(|e| {
                err!(
                    "{e}; `git fetch {} main`{} first",
                    self.remote,
                    if shallow {
                        " --unshallow (this checkout is shallow)"
                    } else {
                        ""
                    }
                )
            })?
            .into_iter()
            .next()
            .ok_or_else(|| err!("no merge base of HEAD with {main}"))?;
        let index = self.index_at(&base)?;
        MEMO.lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(memo_key, index.clone());
        Ok(index)
    }

    /// The paths that differ between the merge base and this working tree (tracked changes and new files) and can change an object.
    pub fn changed_since_base(&self, base: &str) -> Result<Vec<String>> {
        let mut paths = self.lines(&["diff", "--name-only", base, "--"])?;
        paths.extend(self.lines(&["ls-files", "--others", "--exclude-standard"])?);
        paths.retain(|p| affects_objects(p));
        paths.sort();
        paths.dedup();
        Ok(paths)
    }

    /// The entry of `object` in the index of the merge base.
    pub fn base_entry(&self, object: &Path) -> Result<Entry> {
        let rel = self
            .rel_path(object)
            .ok_or_else(|| err!("{}: not in the repository", object.display()))?;
        let index = self.base_index()?;
        index.objects.get(&rel).cloned().ok_or_else(|| {
            err!(
                "{rel}: not in the objects index of {} (a new object: build it with the m68k toolchain, or take the CI artifact of the pull request)",
                index.commit
            )
        })
    }

    /// The key CI's object build attested for `object` (`out/ci-objects/manifest.json`, written by `ci-objects.mjs` in the toolchain image),
    /// only when it was built from the commit this checkout is at: the job that has no toolchain (the test job) takes what the image built
    /// from the same commit. None for any other checkout, so nothing outside CI ever reaches it.
    fn attested_key(&self, object: &Path) -> Option<String> {
        let rel = self.rel_path(object)?;
        let text = std::fs::read_to_string(self.top.join("out/ci-objects/manifest.json")).ok()?;
        let m: serde_json::Value = serde_json::from_str(&text).ok()?;
        let head = self.lines(&["rev-parse", "--verify", "-q", "HEAD"]).ok()?;
        (m.get("commit")?.as_str()? == head.first()?).then_some(())?;
        m.get("keys")?.get(&rel)?.as_str().map(str::to_string)
    }

    /// The key (`source_sha256`) of `object`, never from a sidecar its sources have not vouched for. In this order:
    /// 1. the hash a builder computed from the sources now (`keys`): a local sidecar that names another is stale and refused, and the store's
    ///    build of the computed key replaces it, else the module must be built;
    /// 2. when no hash can be computed (no toolchain): the key CI's image build attested for this very commit, else the index of the merge base, only while no file that can change an object differs
    ///    from the merge base; its sidecar is written from the store;
    /// 3. otherwise it fails and says to build the module with the toolchain.
    ///
    /// An object that is no core object (a fixture) keeps its committed sidecar.
    pub fn key_of(&self, object: &Path, keys: &dyn Keys) -> Result<String> {
        if !self.is_core_object(object) {
            return Provenance::read(object)
                .map(|p| p.source_sha256)
                .ok_or_else(|| {
                    err!(
                        "{}: no provenance sidecar, so the store cannot say which object this is",
                        object.display()
                    )
                });
        }
        if let Some(h) = keys.computed(object) {
            let local = Provenance::read(object).map(|p| p.source_sha256);
            if local.as_deref() != Some(h.as_str()) {
                // a stale or missing sidecar is refused; the store's build of the computed key (and its sidecar) replaces it
                let held = self.adopt(object, &h)?;
                if held.is_none() {
                    return Err(err!(
                        "{}: the sidecar names {}, the sources hash to {h}, and the store does not hold that build: build this module with the toolchain (`patchkit build`)",
                        object.display(),
                        local.as_deref().unwrap_or("nothing")
                    ));
                }
            }
            return Ok(h);
        }
        let (key, sidecar) = self.fallback_key(object)?;
        if let Some((side, text)) = sidecar {
            super::write_atomic(&side, &text)?;
        }
        Ok(key)
    }

    /// The key of a core object whose sources cannot be hashed here (no toolchain): the one CI attested for this very commit, else the
    /// index of the merge base, only while no file that can change an object differs from it. The store's sidecar comes back with the key, for `key_of` to write.
    fn fallback_key(&self, object: &Path) -> Result<(String, Option<(PathBuf, String)>)> {
        if let Some(h) = self.attested_key(object) {
            return Ok((h, None));
        }
        let side = crate::dko::provenance_path(object)
            .ok_or_else(|| err!("{}: not an object file", object.display()))?;
        let entry = self.base_entry(object)?;
        let base = self.base_index()?.commit;
        let hot = self.changed_since_base(&base)?;
        if !hot.is_empty() {
            return Err(err!(
                "{}: the sources hash cannot be computed here and {} file(s) that can change an object differ from the merge base {base} ({}): build this module with the toolchain (`patchkit build`, m68k toolchain) or take the CI artifact of the pull request",
                object.display(),
                hot.len(),
                hot.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        // the store's own sidecar text of that build: the bytes a local build wrote
        let side_name = side
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let text = self.show(&entry.source_sha256, side_name)?;
        match serde_json::from_str::<Provenance>(&text) {
            Ok(p) if p.source_sha256 == entry.source_sha256 => {}
            _ => {
                return Err(err!(
                    "{}: the store's sidecar for source {} does not name that source",
                    object.display(),
                    entry.source_sha256
                ));
            }
        }
        let write = (std::fs::read_to_string(&side).ok().as_deref() != Some(text.as_str()))
            .then_some((side, text));
        Ok((entry.source_sha256, write))
    }

    /// The key of `object` for a reader that only needs to name it (it writes and adopts nothing): the same order as
    /// [`Store::key_of`] but the hash computed from the sources now is not checked against the store, so a source edit with no build yet
    /// names a key the store may not hold: the reader looks it up and treats a miss as a local build. Else the attested key, else the merge base's index, else a loud error.
    pub fn peek_key(&self, object: &Path, keys: &dyn Keys) -> Result<String> {
        if !self.is_core_object(object) {
            return self.key_of(object, keys);
        }
        match keys.computed(object) {
            Some(h) => Ok(h),
            None => self.fallback_key(object).map(|(key, _)| key),
        }
    }

    /// The index of `commit` made from the built objects (object files with their sidecars beside them).
    pub fn index_of_built(&self, commit: &str, objects: &[PathBuf]) -> Result<Index> {
        let mut index = Index {
            commit: commit.into(),
            objects: BTreeMap::new(),
        };
        for obj in objects {
            let rel = self
                .rel_path(obj)
                .ok_or_else(|| err!("{}: not in the repository", obj.display()))?;
            let p = Provenance::read(obj)
                .ok_or_else(|| err!("{}: no readable provenance sidecar", obj.display()))?;
            let bytes = std::fs::read(obj).map_err(|e| err!("{}: {e}", obj.display()))?;
            index.objects.insert(
                rel,
                Entry {
                    source_sha256: p.source_sha256,
                    cflags: p.cflags,
                    object_blob: super::publish::hash_object(&self.top, &bytes, false)?,
                },
            );
        }
        Ok(index)
    }

    /// Every built core object of the working tree: the files under `runtime/` and `services/` `build/` that have a sidecar beside them.
    pub fn built_objects(&self) -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for e in rd.filter_map(|e| e.ok()) {
                let p = e.path();
                let name = e.file_name();
                let name = name.to_string_lossy();
                if p.is_dir() {
                    if name != "node_modules" && name != "target" {
                        walk(&p, out);
                    }
                } else if let Some(stem) = name.strip_suffix(dksharc::dko::PROVENANCE_SUFFIX)
                    && p.parent().is_some_and(|d| d.ends_with("build"))
                {
                    let obj = p.with_file_name(format!("{stem}{}", dksharc::dko::OBJECT_SUFFIX));
                    if obj.is_file() {
                        out.push(obj);
                    }
                }
            }
        }
        let mut out = vec![];
        for tree in ["runtime", "services"] {
            walk(&self.top.join(tree), &mut out);
        }
        out.sort();
        out
    }
}

#[cfg(test)]
mod tests;
