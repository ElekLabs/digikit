// Rule `ui-layers`: the UI layers of docs/design/design-system.md ("UI layers"). Each layer uses only the layers below it:
// screens, focus, components (behaviour in packages/dkcontrols, drawing in the SDK headers), then widgets, layout and metrics, then the canvas.
// One entry of RULES per rule: the folders it reads, the include it forbids, and what to do instead. EXCEPTIONS lists a known break with its reason and the plan step that removes it.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, normalize } from 'node:path';
import { parse } from 'smol-toml';
import { lineOf, splitlines, violation } from './violation.mjs';

const UI = 'sdk/include/dk/ui';
const INCLUDE_ROOT = 'sdk/include';
const ui = (...dirs) => dirs.map((d) => `${UI}/${d}`);
// The C drawing components of the system package draw the same layer as the headers of components.
const DRAWING_C = ['runtime/apps/ui-components'];

/** `from`: folders read (.h and .c); `forbid`: an `#include` path pattern, matched on every file reached through includes; `why` and `instead` fill the message. The table owns the folder list. */
export const RULES = [
  {
    id: 'drawing-no-input',
    from: [...ui('components', 'widgets', 'layout', 'metrics', 'gen'), ...DRAWING_C],
    forbid: /^dk\/(ui\/controls\/|platform\/input_event\.h|shared\/keys\.h)/,
    why: 'a drawing header handles no keys or input events',
    instead: 'put the key handling in packages/dkcontrols and let the screen connect the two',
  },
  {
    id: 'basics-no-components',
    from: ui('widgets', 'layout', 'metrics', 'gen'),
    forbid: /^dk\/ui\/(components\/|ui\.h$)/,
    why: 'a widget, layout or metrics header includes a component (or dk/ui/ui.h, which includes every component), a layer above it',
    instead: 'move the shared part down into widgets, layout or metrics',
  },
];

/** Known breaks: `file` (relative) includes `include`. Each has the reason and the plan step that removes it. */
export const EXCEPTIONS = [
  {
    file: 'runtime/apps/ui-components/part.c',
    include: 'src/focus_list.c',
    reason: 'the package part is one unit and includes the focus draw (see the entry below)',
    removedBy: 'the same step as the entry below',
  },
  {
    file: 'runtime/apps/ui-components/src/focus_list.c',
    include: 'dk/ui/controls/focus.h',
    reason:
      "dk_focus_list_draw is a focus-layer function: it reads the cursor of the module's focus and draws the list over it. It is the one connector of focus and drawing in the package; the draws it calls (browser_list.c) include no controls header",
    removedBy:
      'a focus folder beside the drawing sources, when the second focus draw (the panels) needs one (docs/plans/digikit-menu.md, components step 2)',
  },
];

/** The pure behaviour crate: it may use only these repository crates, and none that draws. */
export const BEHAVIOUR_CRATE = { dir: 'packages/dkcontrols', allowed: new Set(['dkrt-sdk']) };

function sources(dir) {
  if (!existsSync(dir)) return [];
  const out = [];
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out.push(...sources(p));
    else if (/\.[hc]$/.test(name)) out.push(p);
  }
  return out;
}

const INCLUDE = /^\s*#\s*include\s*([<"])([^>"]+)[>"]/;

/** The file an include names: next to the includer for "x", else under sdk/include; null when it is neither (a system header). */
function resolve(root, file, quote, name) {
  const candidates =
    quote === '"' ? [join(dirname(file), name), join(root, INCLUDE_ROOT, name)] : [join(root, INCLUDE_ROOT, name)];
  return candidates.map(normalize).find((c) => existsSync(c) && statSync(c).isFile()) ?? null;
}

/** The first forbidden include reached from `file` through its includes (the chain of files), or null. */
function reaches(root, rule, file, seen) {
  for (const line of splitlines(readFileSync(file, 'utf8'))) {
    const m = INCLUDE.exec(line);
    if (!m) continue;
    if (rule.forbid.test(m[2])) return [m[2]];
    const next = resolve(root, file, m[1], m[2]);
    if (!next || seen.has(next)) continue;
    seen.add(next);
    const deeper = reaches(root, rule, next, seen);
    if (deeper) return [m[2], ...deeper];
  }
  return null;
}

export function checkUiLayers(root) {
  const out = [];
  for (const rule of RULES) {
    for (const dir of rule.from) {
      for (const f of sources(join(root, dir))) {
        const rel = f.slice(root.length + 1);
        splitlines(readFileSync(f, 'utf8')).forEach((line, i) => {
          const m = INCLUDE.exec(line);
          if (!m) return;
          if (EXCEPTIONS.some((e) => e.file === rel && e.include === m[2])) return;
          const chain = rule.forbid.test(m[2])
            ? [m[2]]
            : (() => {
                const next = resolve(root, f, m[1], m[2]);
                const deeper = next ? reaches(root, rule, next, new Set([f, next])) : null;
                return deeper ? [m[2], ...deeper] : null;
              })();
          if (!chain) return;
          const via = chain.length > 1 ? `, through ${chain.join(' -> ')}` : '';
          out.push(
            violation(`${rel}:${i + 1}`, 'ui-layers', `${rule.id}: ${rule.why} (${chain.at(-1)}${via})`, rule.instead),
          );
        });
      }
    }
  }
  const manifest = join(root, BEHAVIOUR_CRATE.dir, 'Cargo.toml');
  const text = readFileSync(manifest, 'utf8');
  // Only [dependencies]: any entry (path, workspace, version-only or a table) counts under its real package name.
  for (const [key, spec] of Object.entries({ ...parse(text).dependencies })) {
    const name = typeof spec === 'object' && typeof spec.package === 'string' ? spec.package : key;
    if (BEHAVIOUR_CRATE.allowed.has(name)) continue;
    out.push(
      violation(
        `${BEHAVIOUR_CRATE.dir}/Cargo.toml:${lineOf(text, key)}`,
        'ui-layers',
        `behaviour-no-drawing: the behaviour crate depends on ${name}`,
        'keep drawing out of the behaviour half; allow a plain no_std crate in BEHAVIOUR_CRATE only if it draws nothing',
      ),
    );
  }
  return out;
}
