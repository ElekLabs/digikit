// Rule `host-tools`: no package depends on a host-tools package (a package named `*-tools`). The program `patchkit` holds what shapes a device byte and what a device
// test runs; `patchkit-tools` holds the commands that only read and report (docs/plans/narrow-device-deps.md). The key of a device test
// follows what cargo compiled into `patchkit`, so a dependency on the tools package would put the tools back into that key.
import { readFileSync } from 'node:fs';
import { join, normalize } from 'node:path';
import { read } from '../toml.mjs';
import { workspaceMembers } from '../cargo-members.mjs';
import { lineOf, violation } from './violation.mjs';

/** The convention: a workspace package whose name ends in `-tools` is a host-tools package (the tree names it, no list). */
const isHostTools = (root, folder) => String(read(root, join(folder, 'Cargo.toml')).package?.name).endsWith('-tools');

const KINDS = ['dependencies', 'dev-dependencies', 'build-dependencies'];

/** The repository folders a manifest depends on by path, in every dependency table. */
const pathDependencies = (manifest, folder) =>
  [manifest, ...Object.values(manifest.target ?? {})]
    .flatMap((section) => KINDS.map((kind) => section[kind] ?? {}))
    .flatMap((table) => Object.values(table))
    .filter((dep) => dep?.path)
    .map((dep) => normalize(join(folder, dep.path)));

export function checkHostTools(root) {
  const out = [];
  const members = workspaceMembers(root);
  const hostTools = members.filter((f) => isHostTools(root, f));
  for (const folder of members.filter((f) => !hostTools.includes(f))) {
    const manifest = read(root, join(folder, 'Cargo.toml'));
    for (const dep of pathDependencies(manifest, folder).filter((d) => hostTools.includes(d))) {
      const text = readFileSync(join(root, folder, 'Cargo.toml'), 'utf8');
      out.push(
        violation(
          `${folder}/Cargo.toml:${lineOf(text, dep.split('/').at(-1))}`,
          'host-tools',
          `${folder} depends on the host-tools package ${dep}, which would put its sources in the key of the device tests`,
          'move what both need into a library crate that both link',
        ),
      );
    }
  }
  return out;
}
