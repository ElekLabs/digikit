// `rust-clippy` of the standalone crates, for the Nx plugin of tools/nx/plugins/cargo-crates.mjs and for `clippy.mjs --own` and `--fetch`.
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { read } from './toml.mjs';

// A crate below these folders with a `[workspace]` of its own is no member of the repository workspace, so the ratchet above misses it.
const OWN_ROOTS = ['runtime', 'services', 'packages'];
// The folders that already are Nx projects (tools/nx/modules.mjs, project.json).
const PROJECT_FILES = ['module.toml', 'project.json'];

/** The crates among `manifests` that are a workspace of their own. */
export const ownWorkspaces = (workspaceRoot, manifests) =>
  manifests
    .filter((file) => OWN_ROOTS.some((r) => file.startsWith(`${r}/`)))
    .filter((file) => {
      // one without a lock is out: `patchkit gen` rewrites packages/service-declarations for each new service and writes no lock
      if (!existsSync(join(workspaceRoot, dirname(file), 'Cargo.lock'))) return false;
      const toml = read(workspaceRoot, file);
      return toml.workspace && toml.package;
    })
    .map(dirname)
    .toSorted();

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
      const target = {
        executor: 'nx:run-commands',
        // uncached: nothing proves what these builds read (cargo-depfiles.mjs knows the workspace members only)
        cache: false,
        // the crates' own files only: `nx affected` takes a whole project for any file input of one of its targets, so a dependency
        // or a script here would add projects with all their targets
        inputs: crates.flatMap((c) => [`{workspaceRoot}/${c}/{Cargo.toml,Cargo.lock}`, `{workspaceRoot}/${c}/**/*.rs`]),
        outputs: [],
        options: { command: `node tools/nx/clippy.mjs --own ${crates.join(' ')}`, cwd: '.' },
      };
      return [root, { ...(name && { name }), targets: { 'rust-clippy': target } }];
    }),
  );
};

export const MANIFESTS = `{Cargo.toml,${OWN_ROOTS.map((r) => `${r}/**/Cargo.toml`).join(',')}}`;
