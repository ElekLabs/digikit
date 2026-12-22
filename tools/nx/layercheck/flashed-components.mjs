// Rule `flashed-components`: flashed code (the runtime core, the platform adapters, the installer: image modules whose role is not `app` or `service`) never includes a UI component
// (<dk/ui/components/...>, or <dk/ui/ui.h>, which includes them all). A component that draws or holds behaviour lives in the system package (docs/design/design-system.md, "Where
// component code lives"), so safe mode and a core-only boot, which run without the package, must not depend on one.
import { readFileSync } from 'node:fs';
import { classify, moduleSources, rel, suffix } from './modules.mjs';
import { splitlines, violation } from './violation.mjs';

const FLASHED_ROLES = new Set(['runtime', 'adapter', 'installer', 'cf2']);
const COMPONENT_INCLUDE = /^\s*#\s*include\s*[<"][^>"]*\bdk\/ui\/(components\/|ui\.h)/;

export function checkFlashedComponents(root, mods) {
  const out = [];
  for (const m of mods) {
    if (classify(root, m) !== 'core' || !FLASHED_ROLES.has(m.mod.role)) continue;
    for (const f of moduleSources(m)) {
      if (suffix(f) === '.rs') continue;
      splitlines(readFileSync(f, 'utf8')).forEach((line, i) => {
        if (!COMPONENT_INCLUDE.test(line)) return;
        out.push(
          violation(
            `${rel(root, f)}:${i + 1}`,
            'flashed-components',
            `flashed code (${m.id}) includes a UI component, which lives in the system package`,
            'draw through the stock UI of core/ui, or move the code into the package (runtime/apps)',
          ),
        );
      });
    }
  }
  return out;
}
