// Rule `leaf-crates`: a leaf crate imports no repository crate (no path dependency), so every layer can link it.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { lineOf, violation } from './violation.mjs';

/** The leaf crates: pure models and formats that the runtime, patchkit and the tools all use. */
export const LEAF_CRATES = ['packages/chain'];

export function checkLeafCrates(root) {
  const out = [];
  for (const dir of LEAF_CRATES) {
    const file = join(root, dir, 'Cargo.toml');
    if (!existsSync(file)) {
      out.push(
        violation(
          `${dir}/Cargo.toml`,
          'leaf-crates',
          'the leaf crate has no manifest',
          'fix LEAF_CRATES in tools/nx/layercheck/leaf-crates.mjs',
        ),
      );
      continue;
    }
    const text = readFileSync(file, 'utf8');
    for (const line of text.split('\n')) {
      if (
        /^\s*[\w-]+\s*=\s*\{[^}]*\bpath\s*=/.test(line) ||
        (/^\s*path\s*=/.test(line) && !/^\s*path\s*=\s*"src\//.test(line))
      ) {
        out.push(
          violation(
            `${dir}/Cargo.toml:${lineOf(text, line)}`,
            'leaf-crates',
            `a leaf crate depends on a repository crate (${line.trim()})`,
            'move the shared code into the leaf, or give up the leaf',
          ),
        );
      }
    }
  }
  return out;
}
