// Rewrites the include paths of the SDK headers that moved into their surfaces (docs/plans/sdk-surface-selection.md "mechanical part").
// Run it on a branch that was cut before the move, then regenerate the generated files with `patchkit gen`:
//
//   node tools/devtools/sdk-surface-rewrite.mjs            rewrite every tracked text file in place, print the count
//   node tools/devtools/sdk-surface-rewrite.mjs --check    change nothing; exit 1 and list the files that still use an old path
//   node tools/devtools/sdk-surface-rewrite.mjs PATH...    only these files or folders
//
// Idempotent: the old forms are matched and the new forms never are, so a second run changes nothing. Generated files (their first
// lines say "Do not edit") are skipped: `patchkit gen` writes them.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
// Never rewritten: this file; platform.rs, which is part of the SVC_ABI hash (a reworded comment changes the ABI word of every service file, so it is
// reworded together with the next change of that hash); and the example route strings of the docs site, which are no header paths.
const SKIP = new Set([
  'tools/devtools/sdk-surface-rewrite.mjs',
  'runtime/core/abi/src/platform.rs',
  'apps/web/src/docs/sdk-route.mjs',
  'apps/web/tests/sdk-docs.test.ts',
]);

/** The surface folder of a provider's imports (`samples` is the `sample` surface); `handles` is shared. */
const PROVIDERS = {
  dsp_link: 'dsp_link',
  fx: 'fx',
  input: 'input',
  machines: 'machines',
  project: 'project',
  runtime: 'runtime',
  samples: 'sample',
  sdhc_large: 'sdhc_large',
  sequencer: 'sequencer',
  ui: 'ui',
  usb_bulk: 'usb_bulk',
};

/** [old include path below dk/, new path] in the order they are tried (longer old paths first). */
export const MOVES = [
  ...Object.entries(PROVIDERS).map(([p, s]) => [`gen/imports/${p}.h`, `${s}/gen/imports.h`]),
  ['gen/imports/handles.h', 'shared/handles.h'],
  ['gen/imports.h', 'shared/imports.h'],
  ['gen/keys.h', 'shared/keys.h'],
  ['gen/limits.h', 'shared/limits.h'],
  ['gen/log_kinds.h', 'shared/log_kinds.h'],
  ['gen/records.h', 'shared/records.h'],
  ['gen/machine_consts.h', 'machines/gen/machine_consts.h'],
  ['gen/machine.h', 'machines/gen/machine.h'],
  ['gen/fx_consts.h', 'fx/gen/fx_consts.h'],
  ['gen/fx.h', 'fx/gen/fx.h'],
  ['gen/page_consts.h', 'page/gen/page_consts.h'],
  ['gen/sample.h', 'sample/gen/sample.h'],
  ['ui.h', 'ui/ui.h'],
  ['query.h', 'runtime/query.h'],
  ['wire.h', 'runtime/wire.h'],
];

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
// `dk/` not preceded by a name character (`sdk/include/dk/...` is fine: the character before `dk` is a slash), and the old path ends at its name:
// `dk/ui.h` is not `dk/platform/ui.h` nor `dk/ui/ui.h`, and `dk/gen/fx.h` is not `dk/gen/fx_consts.h`.
const RULES = MOVES.map(([from, to]) => [
  new RegExp(`(?<![A-Za-z0-9_])dk/${escape(from)}(?![A-Za-z0-9_])`, 'g'),
  `dk/${to}`,
]);

/** `text` with every old path replaced. */
export const rewrite = (text) => RULES.reduce((t, [re, to]) => t.replace(re, to), text);

const TEXT = /\.(c|h|inc|s|rs|toml|md|mjs|ts|tsx|js|json|py|sh|yml|yaml|txt)$/;
const generated = (text) => /Do not edit/.test(text.slice(0, 400));

function main() {
  const args = process.argv.slice(2);
  const check = args.includes('--check');
  const paths = args.filter((a) => !a.startsWith('--'));
  const tracked = execFileSync('git', ['ls-files', '-z', ...paths], { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 28 })
    .split('\0')
    .filter((f) => f && TEXT.test(f) && !SKIP.has(f));
  const changed = [];
  for (const f of tracked) {
    const path = join(ROOT, f);
    if (!existsSync(path) || !statSync(path).isFile() || statSync(path).size > 4_000_000) continue;
    const text = readFileSync(path, 'utf8');
    if (generated(text)) continue;
    const next = rewrite(text);
    if (next === text) continue;
    changed.push(f);
    if (!check) writeFileSync(path, next);
  }
  if (check) {
    if (changed.length) console.error(`old SDK paths in:\n  ${changed.join('\n  ')}`);
    process.exit(changed.length ? 1 : 0);
  }
  console.log(`${changed.length} files rewritten`);
  // What a file-name rewrite cannot map: globs and folder names (`dk/gen/**`, `dk/gen/imports/`). Fix those by hand.
  const left = tracked.filter((f) => {
    const text = existsSync(join(ROOT, f)) ? readFileSync(join(ROOT, f), 'utf8') : '';
    return /(?<![A-Za-z0-9_])dk\/gen\b/.test(text) && !generated(text);
  });
  if (left.length)
    console.log(`still name the old folder dk/gen (globs, folders), fix by hand:\n  ${left.join('\n  ')}`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
