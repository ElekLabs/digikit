// The UI layers, checked by Clang (`-fmodules-decluse`): each file of map.mjs is preprocessed as a part of its layer, so an include of a layer it does not use fails with its file and line.
// Run by the Nx target `ui-layers` (lint tier). `node tools/lint/ui-layers/check.mjs`; `--cc PATH` picks another clang.
import { execFile } from 'node:child_process';
import { existsSync, globSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs, promisify } from 'node:util';
import { EXCEPTIONS, HEADER_ROOT, INCLUDE_DIRS, LAYERS, SCREEN_DIRS } from './map.mjs';

const run = promisify(execFile);
const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const { values: args } = parseArgs({ options: { cc: { type: 'string', default: 'clang' } } });

const files = (pattern) => globSync(pattern, { cwd: root }).filter((f) => statSync(join(root, f)).isFile());
const QUOTED = /^\s*#\s*include\s*"([^"]+)"/gm;

/** Every file of the map with its layer. */
function assign() {
  const layerOf = new Map();
  const put = (f, layer) => layerOf.has(f) || layerOf.set(f, layer);
  for (const layer of LAYERS) for (const glob of layer.files ?? []) for (const f of files(glob)) put(f, layer.name);
  const screens = SCREEN_DIRS.flatMap((d) => files(`${d}/**/*_screen.{c,h}`));
  for (const f of screens) put(f, 'screens');
  for (const f of SCREEN_DIRS.flatMap((d) => files(`${d}/**/*_view.h`))) put(f, 'system');
  // the data of the screens: what they include from their own folders
  const next = [...screens];
  while (next.length) {
    const f = next.pop();
    for (const [, name] of readFileSync(join(root, f), 'utf8').matchAll(QUOTED)) {
      const header = relative(root, resolve(root, dirname(f), name));
      if (!existsSync(join(root, header)) || layerOf.has(header)) continue;
      put(header, 'data');
      next.push(header);
    }
  }
  for (const f of files(`${HEADER_ROOT}/**/*.h`)) put(f, 'system');
  return layerOf;
}

function moduleMap(layerOf) {
  return LAYERS.map((layer) => {
    const headers = [...layerOf]
      .filter(([f, l]) => l === layer.name && f.endsWith('.h'))
      .map(([f]) => `  textual header "${join(root, f)}"`);
    return [`module ${layer.name} {`, ...headers, ...layer.uses.map((u) => `  use ${u}`), '}'].join('\n');
  }).join('\n');
}

/** The layer of an included name, for the message. */
function layerOfInclude(layerOf, from, name) {
  for (const dir of [dirname(from), ...INCLUDE_DIRS]) {
    const found = layerOf.get(relative(root, resolve(root, dir, name)));
    if (found) return found;
  }
  return null;
}

const REFUSED =
  /^(.+?):(\d+):\d+: (?:fatal )?error: module \S+ does not (?:directly )?depend on a module exporting '([^']+)'/;

async function check(file, layer, map, stub, layerOf) {
  const source = file.endsWith('.c') ? join(root, file) : stub;
  if (source === stub) writeFileSync(stub, `#include "${join(root, file)}"\n`);
  const flags = [
    '-MM',
    '-std=c11',
    ...INCLUDE_DIRS.flatMap((d) => ['-I', join(root, d)]),
    ...['-fmodules-decluse', `-fmodule-map-file=${map}`, `-fmodule-name=${layer.name}`].flatMap((f) => ['-Xclang', f]),
  ];
  let out;
  try {
    out = (await run(args.cc, [...flags, source], { maxBuffer: 1 << 24 })).stdout;
  } catch (error) {
    if (error.code === 'ENOENT')
      throw new Error(`ui-layers needs clang: ${args.cc} is not there. Install clang, or pass --cc PATH.`, {
        cause: error,
      });
    const found = [];
    for (const line of String(error.stderr).split('\n')) {
      const m = REFUSED.exec(line);
      if (!m) {
        if (/error:/.test(line)) found.push(`${line.replace(`${root}/`, '')}`);
        continue;
      }
      const where = relative(root, resolve(root, m[1]));
      const include = m[3];
      if (EXCEPTIONS.some((e) => e.file === where && e.include === include)) continue;
      const to = layerOfInclude(layerOf, where, include) ?? 'no';
      found.push(
        `${where}:${m[2]}: ui-layers: the ${layer.name} layer includes ${include} (${to} layer). Instead: ${layer.instead}.`,
      );
    }
    return found;
  }
  // a repository header that no layer names would be let through by Clang
  return out
    .replace(/^[^:]*:/, '')
    .split(/[\s\\]+/)
    .filter(Boolean)
    .map((f) => relative(root, resolve(f)))
    .filter((f) => !f.startsWith('..') && f !== file && !layerOf.has(f))
    .map(
      (f) =>
        `${file}:1: ui-layers: includes ${f}, which no layer names. Instead: add it to tools/lint/ui-layers/map.mjs.`,
    );
}

const layerOf = assign();
const temp = mkdtempSync(join(tmpdir(), 'ui-layers-'));
try {
  const map = join(temp, 'ui.modulemap');
  writeFileSync(map, moduleMap(layerOf));
  const queue = [...layerOf].filter(([, name]) => !LAYERS.find((l) => l.name === name).unchecked);
  const found = new Set();
  await Promise.all(
    Array.from({ length: availableParallelism() }, async (_, worker) => {
      const stub = join(temp, `stub${worker}.c`);
      for (let entry = queue.pop(); entry; entry = queue.pop()) {
        const [file, name] = entry;
        for (const line of await check(
          file,
          LAYERS.find((l) => l.name === name),
          map,
          stub,
          layerOf,
        ))
          found.add(line);
      }
    }),
  );
  if (found.size) {
    console.error([...found].toSorted().join('\n'));
    process.exitCode = 1;
  } else {
    console.log(`ui-layers: ${[...layerOf].filter(([, l]) => l !== 'system').length} files keep the layers`);
  }
} finally {
  rmSync(temp, { recursive: true, force: true });
}
