// Rule `pure-crates`: a crate of plain rules depends only on the crates it lists, so the dependencies stay one way. packages/dkcontrols is the
// behaviour half of a component and depends on no crate that draws (docs/design/design-system.md "UI layers"). packages/device-model says
// what a device is and depends on no crate of the repository (docs/design/device-model.md). The include rules of the UI layers are Clang's
// (tools/lint/ui-layers); a crate dependency is not an include.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';
import { lineOf, violation } from './violation.mjs';

/** The pure crates: each may depend only on the crates in `allowed`. */
export const PURE_CRATES = [
  {
    dir: 'packages/dkcontrols',
    what: 'the behaviour crate',
    allowed: new Set(['dkrt-sdk']),
    instead: 'keep drawing out of the behaviour half; allow a plain no_std crate only if it draws nothing',
  },
  {
    dir: 'packages/device-model',
    what: 'the device model',
    allowed: new Set(['serde', 'toml']),
    instead:
      'pass the fact in as data: what knows the firmware, a service or a module depends on the model, never the reverse',
  },
];

export function checkPureCrates(root) {
  const out = [];
  for (const { dir, what, allowed, instead } of PURE_CRATES) {
    const text = readFileSync(join(root, dir, 'Cargo.toml'), 'utf8');
    // Only [dependencies]: any entry (path, workspace, version-only or a table) counts under its real package name.
    for (const [key, spec] of Object.entries({ ...parse(text).dependencies })) {
      const name = typeof spec === 'object' && typeof spec.package === 'string' ? spec.package : key;
      if (allowed.has(name)) continue;
      out.push(
        violation(`${dir}/Cargo.toml:${lineOf(text, key)}`, 'pure-crates', `${what} depends on ${name}`, instead),
      );
    }
  }
  return out;
}
