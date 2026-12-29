// The crates under services/. A service is a folder, so the rules that hold for every one of them read the folders and no list names a service: cargo.mjs caches its tests and
// clippy (HERMETIC), rust-files.mjs formats it in CI.
import { join } from 'node:path';
import { workspaceMembers } from './cargo-members.mjs';
import { read } from './toml.mjs';

/** The package names of the crates under services/ of the workspace at `workspaceRoot`, in folder order. */
export const serviceCrates = (workspaceRoot) =>
  workspaceMembers(workspaceRoot)
    .filter((member) => member.startsWith('services/'))
    .map((member) => read(workspaceRoot, join(member, 'Cargo.toml')).package.name);
