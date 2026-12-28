// `rust-clippy` of the standalone crates, for the Nx plugin of tools/nx/cargo.mjs and for `clippy.mjs --own` and `--fetch`.
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathDeps } from './path-deps.mjs';
import { read } from './toml.mjs';

// A crate below these folders with a `[workspace]` of its own is no member of the repository workspace, so the ratchet above misses it.
const OWN_ROOTS = ['runtime', 'services', 'packages'];
// packages/service-declarations is one because cargo refuses it as a root member ("multiple workspace roots"): it has its own Cargo.lock.
// The folders that already are Nx projects (tools/nx/modules.mjs, project.json).
const PROJECT_FILES = ['module.toml', 'project.json'];

/** The crates among `manifests` that are a workspace of their own. */
export const ownWorkspaces = (workspaceRoot, manifests) =>
  manifests
    .filter((file) => OWN_ROOTS.some((r) => file.startsWith(`${r}/`)))
    .filter((file) => {
      const toml = read(workspaceRoot, file);
      return toml.workspace && toml.package;
    })
    .map(dirname)
    .toSorted();

// The folders of a crate and of its path dependencies, transitively: what clippy compiles of the repository.
const pathClosure = (workspaceRoot, dir, seen = new Set()) => {
  if (!seen.has(dir)) {
    seen.add(dir);
    for (const dep of pathDeps(workspaceRoot, dir)) pathClosure(workspaceRoot, dep, seen);
  }
  return seen;
};

// The nearest folder that is a project, else the crate's own. A project nested in another would take its files out of the outer one.
const owningProject = (workspaceRoot, dir) => {
  for (let at = dir; at.includes('/'); at = dirname(at))
    if (PROJECT_FILES.some((f) => existsSync(join(workspaceRoot, at, f)))) return { root: at };
  return { root: dir, name: read(workspaceRoot, join(dir, 'Cargo.toml')).package.name };
};

/** `rust-clippy` of the standalone crates among `manifests`, by the project that owns each (tools/nx/clippy.mjs `--own`). */
export const ownClippyProjects = (workspaceRoot, manifests) => {
  const owned = new Map();
  for (const dir of ownWorkspaces(workspaceRoot, manifests)) {
    const { root, name } = owningProject(workspaceRoot, dir);
    if (!owned.has(root)) owned.set(root, { name, crates: [] });
    owned.get(root).crates.push(dir);
  }
  return Object.fromEntries(
    [...owned].map(([root, { name, crates }]) => {
      const dirs = [...new Set(crates.flatMap((c) => [...pathClosure(workspaceRoot, c)]))].toSorted();
      const target = {
        executor: 'nx:run-commands',
        // uncached: nothing proves what these builds read (cargo-depfiles.mjs knows the workspace members only)
        cache: false,
        inputs: [
          ...dirs.flatMap((d) => [`{workspaceRoot}/${d}/{Cargo.toml,Cargo.lock}`, `{workspaceRoot}/${d}/**/*.rs`]),
          '{workspaceRoot}/tools/nx/clippy.mjs',
          '{workspaceRoot}/tools/nx/rust-env.mjs',
        ],
        outputs: [],
        options: { command: `node tools/nx/clippy.mjs --own ${crates.join(' ')}`, cwd: '.' },
      };
      return [root, { ...(name && { name }), targets: { 'rust-clippy': target } }];
    }),
  );
};

export const MANIFESTS = `{Cargo.toml,${OWN_ROOTS.map((r) => `${r}/**/Cargo.toml`).join(',')}}`;
