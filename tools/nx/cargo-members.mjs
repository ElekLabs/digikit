// The members of the Cargo workspace, in the order of Cargo.toml. A member written `folder/*` stands for every folder under `folder` that holds a Cargo.toml (Cargo's own glob rule,
// the only glob the workspace uses): a service is a folder, and no line of the workspace names it.
import { existsSync, readdirSync } from 'node:fs';
import { join, normalize } from 'node:path';
import { read } from './toml.mjs';
import { once } from './graph-build.mjs';

/** The member folders of the workspace at `workspaceRoot`, relative to it, globs expanded and sorted within a glob. */
export const workspaceMembers = (workspaceRoot) =>
  once(`workspaceMembers\0${workspaceRoot}`, () => {
    const out = [];
    for (const member of read(workspaceRoot, 'Cargo.toml').workspace?.members ?? []) {
      if (!member.endsWith('/*')) {
        out.push(member);
        continue;
      }
      const dir = member.slice(0, -2);
      if (/[?*[]/.test(dir)) throw new Error(`Unsupported Cargo workspace member glob ${member}`);
      const folder = join(workspaceRoot, dir);
      if (!existsSync(folder)) continue;
      for (const entry of readdirSync(folder, { withFileTypes: true }).toSorted((a, b) => (a.name < b.name ? -1 : 1)))
        if (entry.isDirectory() && existsSync(join(folder, entry.name, 'Cargo.toml'))) out.push(`${dir}/${entry.name}`);
    }
    return out;
  });

const KINDS = ['dependencies', 'dev-dependencies', 'build-dependencies'];

/** Normalized repo-relative roots of the path dependencies of a crate (all dependency tables). */
export const pathDeps = (workspaceRoot, crateRoot, kinds = KINDS) => {
  const t = read(workspaceRoot, join(crateRoot, 'Cargo.toml'));
  const tables = [t, ...Object.values(t.target ?? {})].flatMap((s) => kinds.map((k) => s[k] ?? {}));
  const deps = tables.flatMap((tbl) =>
    Object.values(tbl)
      .filter((d) => d?.path)
      .map((d) => normalize(join(crateRoot, d.path))),
  );
  return [...new Set(deps)];
};

/** Package names of the path dependencies of a crate, transitively. */
export const pathDepNames = (workspaceRoot, crateRoot, kinds = KINDS, seen = new Set()) => {
  for (const dep of pathDeps(workspaceRoot, crateRoot, kinds)) {
    const { name } = read(workspaceRoot, join(dep, 'Cargo.toml')).package;
    if (seen.has(name)) continue;
    seen.add(name);
    pathDepNames(workspaceRoot, dep, kinds, seen);
  }
  return [...seen].toSorted();
};
