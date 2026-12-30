// Rule `imports`: <dk/platform/ui.h> against the imports of sdk/decl against the runtime's `optional` list.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';
import { hasDecl, importFiles } from '../../../packages/runtime-abi/src/sdk-decl.ts';
import { lineOf, violation } from './violation.mjs';

const UI_FN = /^(?!typedef)[A-Za-z_][A-Za-z0-9_ *]*?\b(dk_ui_[a-z_]+)\(/gm;
const RT_MANIFEST = 'runtime/core/module.toml';
const sorted = (set) => [...set].toSorted();

/** `file:line` of the [[import]] named `n`. */
function where(files, n) {
  const f = files.find((x) => x.imports.some((i) => i.name === n));
  return `${f.file}:${lineOf(f.text, `name = "${n}"`)}`;
}

export function checkImports(root) {
  const ui = join(root, 'sdk/include/dk/platform/ui.h');
  if (!hasDecl(root)) return [];
  const files = importFiles(root);
  const imports = files.flatMap((f) => f.imports);
  const out = [];
  // A service import without `kind` has its prototype generated into <dk/shared/imports.h>; the others are declared by hand in <dk/platform/ui.h>.
  const uiImports = new Set(
    imports.filter((i) => i.requires === 'core/ui' && (i.kind || !i.service)).map((i) => i.name),
  );
  if (existsSync(ui)) {
    const uiText = readFileSync(ui, 'utf8');
    const declared = new Set([...uiText.matchAll(UI_FN)].map((m) => m[1]));
    for (const n of sorted(declared).filter((x) => !uiImports.has(x))) {
      out.push(
        violation(
          `sdk/include/dk/platform/ui.h:${lineOf(uiText, `${n}(`)}`,
          'imports',
          `${n} is declared in <dk/platform/ui.h> but is no [[import]] of sdk/decl/imports with requires = "core/ui"`,
          'add the [[import]] (with sig and absent), so a content module can call it',
        ),
      );
    }
    for (const n of sorted(uiImports).filter((x) => !declared.has(x))) {
      out.push(
        violation(
          where(files, n),
          'imports',
          `${n} is an import of core/ui but <dk/platform/ui.h> does not declare it`,
          'declare it in <dk/platform/ui.h> or remove the [[import]]',
        ),
      );
    }
  }
  const runtime = join(root, RT_MANIFEST);
  if (existsSync(runtime)) {
    const runtimeText = readFileSync(runtime, 'utf8');
    const optional = new Set((parse(runtimeText).object ?? []).flatMap((o) => o.optional ?? []));
    const needed = new Set(imports.filter((i) => i.requires).map((i) => i.name));
    for (const n of sorted(needed).filter((x) => !optional.has(x))) {
      out.push(
        violation(
          `${RT_MANIFEST}:${lineOf(runtimeText, 'optional')}`,
          'imports',
          `${n} is an import of another module but is not in the runtime's optional list`,
          'add it to `optional`, or patchkit cannot link the runtime when that module is missing',
        ),
      );
    }
  }
  return out;
}
