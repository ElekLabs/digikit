// Rule `ui-layers`: the UI layers of docs/design/design-system.md ("UI layers"). Each layer uses only the layers below it:
// screens, focus, components (behaviour in packages/dkcontrols, drawing in the SDK headers), then widgets, layout and metrics, then the canvas.
// One entry of RULES per rule: the folders it reads, the include it forbids, and what to do instead. EXCEPTIONS lists a known break with its reason and the plan step that removes it.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { lineOf, splitlines, violation } from './violation.mjs';

const UI = 'sdk/include/dk/ui';
const DRAWING_BELOW_FOCUS = ['components', 'widgets', 'layout', 'metrics'].map((d) => `${UI}/${d}`);
const BASICS = ['widgets', 'layout', 'metrics'].map((d) => `${UI}/${d}`);
const BELOW_SCREENS = ['components', 'widgets', 'layout', 'metrics', 'controls'].map((d) => `${UI}/${d}`);

/** `from`: folders read (headers); `forbid`: an `#include` path pattern; `why` and `instead` fill the message. */
export const RULES = [
  {
    id: 'drawing-no-input',
    from: DRAWING_BELOW_FOCUS,
    forbid: /^dk\/(ui\/controls\/|platform\/input_event\.h|shared\/keys\.h)/,
    why: 'a drawing header handles no keys or input events',
    instead: 'put the key handling in packages/dkcontrols and let the screen connect the two',
  },
  {
    id: 'basics-no-components',
    from: BASICS,
    forbid: /^dk\/ui\/components\//,
    why: 'a widget, layout or metrics header includes a component, which is a layer above it',
    instead: 'move the shared part down into widgets, layout or metrics',
  },
  {
    id: 'nothing-includes-screens',
    from: BELOW_SCREENS,
    forbid: /^dk\/ui\/screens\//,
    why: 'a layer below the screens includes a screen',
    instead: 'a screen composes components; it is never included by them',
  },
];

/** Known breaks: `file` (relative) includes `include`. Each has the reason and the plan step that removes it. */
export const EXCEPTIONS = [];

/** The pure behaviour crate: it may use only these repository crates, and none that draws. */
export const BEHAVIOUR_CRATE = { dir: 'packages/dkcontrols', allowed: new Set(['dkrt-sdk']) };

function headers(dir) {
  if (!existsSync(dir)) return [];
  const out = [];
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out.push(...headers(p));
    else if (name.endsWith('.h')) out.push(p);
  }
  return out;
}

export function checkUiLayers(root) {
  const out = [];
  for (const rule of RULES) {
    for (const dir of rule.from) {
      for (const f of headers(join(root, dir))) {
        const rel = f.slice(root.length + 1);
        splitlines(readFileSync(f, 'utf8')).forEach((line, i) => {
          const m = /^\s*#\s*include\s*[<"]([^>"]+)[>"]/.exec(line);
          if (!m || !rule.forbid.test(m[1])) return;
          if (EXCEPTIONS.some((e) => e.file === rel && e.include === m[1])) return;
          out.push(violation(`${rel}:${i + 1}`, 'ui-layers', `${rule.id}: ${rule.why} (${m[1]})`, rule.instead));
        });
      }
    }
  }
  const manifest = join(root, BEHAVIOUR_CRATE.dir, 'Cargo.toml');
  const text = readFileSync(manifest, 'utf8');
  for (const m of text.matchAll(/^\s*([\w-]+)\s*=\s*\{[^}]*\bpath\s*=/gm)) {
    if (BEHAVIOUR_CRATE.allowed.has(m[1])) continue;
    out.push(
      violation(
        `${BEHAVIOUR_CRATE.dir}/Cargo.toml:${lineOf(text, m[0].trim())}`,
        'ui-layers',
        `behaviour-no-drawing: the behaviour crate depends on ${m[1]}`,
        'keep drawing out of the behaviour half; allow a plain no_std crate in BEHAVIOUR_CRATE only if it draws nothing',
      ),
    );
  }
  return out;
}
