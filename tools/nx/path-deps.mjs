// The path dependencies of a crate, read from its Cargo.toml (cargo is not run).
import { join, normalize } from 'node:path';
import { read } from './toml.mjs';

export const KINDS = ['dependencies', 'dev-dependencies', 'build-dependencies'];

// Normalized repo-relative roots of the path dependencies of a crate (all dependency tables).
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
