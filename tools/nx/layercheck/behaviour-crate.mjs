// Rule `behaviour-crate`: the behaviour half of a component (packages/dkcontrols, docs/design/design-system.md "UI layers") depends on no crate that draws.
// The include rules of the UI layers are Clang's (tools/lint/ui-layers); a crate dependency is not an include.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';
import { lineOf, violation } from './violation.mjs';

/** The pure behaviour crate: it may use only these repository crates, and none that draws. */
export const BEHAVIOUR_CRATE = { dir: 'packages/dkcontrols', allowed: new Set(['dkrt-sdk']) };

export function checkBehaviourCrate(root) {
  const out = [];
  const text = readFileSync(join(root, BEHAVIOUR_CRATE.dir, 'Cargo.toml'), 'utf8');
  // Only [dependencies]: any entry (path, workspace, version-only or a table) counts under its real package name.
  for (const [key, spec] of Object.entries({ ...parse(text).dependencies })) {
    const name = typeof spec === 'object' && typeof spec.package === 'string' ? spec.package : key;
    if (BEHAVIOUR_CRATE.allowed.has(name)) continue;
    out.push(
      violation(
        `${BEHAVIOUR_CRATE.dir}/Cargo.toml:${lineOf(text, key)}`,
        'behaviour-crate',
        `the behaviour crate depends on ${name}`,
        'keep drawing out of the behaviour half; allow a plain no_std crate in BEHAVIOUR_CRATE only if it draws nothing',
      ),
    );
  }
  return out;
}
