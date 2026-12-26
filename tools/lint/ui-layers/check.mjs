// The UI layers, checked by Clang (`-fmodules-decluse`): each file of map.mjs is preprocessed as a part of its layer, so an include of a layer it does not use fails with its file and line.
// A screen file is also parsed on its own, so it compiles against what its own includes declare and nothing else. It also fails a screen file outside screen-dirs.txt.
// Run by the Nx target `ui-layers` (lint tier). `node tools/lint/ui-layers/check.mjs`; `--cc PATH` picks another clang.
import { execFile, execFileSync } from 'node:child_process';
import { existsSync, globSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs, promisify } from 'node:util';
import { EXCEPTIONS, HEADER_ROOT, INCLUDE_DIRS, LAYERS, SCREEN_DIRS } from './map.mjs';

const run = promisify(execFile);
const STORIES = 'packages/dkstories/project.json';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const { values: args } = parseArgs({ options: { cc: { type: 'string', default: 'clang' } } });

const files = (pattern) => globSync(pattern, { cwd: root }).filter((f) => statSync(join(root, f)).isFile());

/** Every file of the map with its layer. */
function assign() {
  const layerOf = new Map();
  const put = (f, layer) => layerOf.has(f) || layerOf.set(f, layer);
  for (const layer of LAYERS) for (const glob of layer.files ?? []) for (const f of files(glob)) put(f, layer.name);
  for (const d of SCREEN_DIRS) for (const f of files(`${d}/**/*_screen.{c,h}`)) put(f, 'screen');
  for (const f of SCREEN_DIRS.flatMap((d) => files(`${d}/**/*_view.h`))) put(f, 'system');
  for (const f of files(`${HEADER_ROOT}/**/*.h`)) put(f, 'system');
  return layerOf;
}

/** The screen list is the one place: every screen file of the tree is in one of its folders, and the Nx targets that read screens have each folder as an input. */
function listProblems(layerOf) {
  const listed = execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  });
  const problems = listed
    .split('\0')
    .filter((f) => /_screen\.[ch]$/.test(f) && existsSync(join(root, f)) && layerOf.get(f) !== 'screen')
    .map(
      (f) =>
        `${f}:1: ui-layers: a screen file outside the screen folders. Instead: move it into one, or add its folder to tools/lint/ui-layers/screen-dirs.txt.`,
    );
  const { inputs } = JSON.parse(readFileSync(join(root, STORIES), 'utf8')).targets['test-host'];
  for (const dir of SCREEN_DIRS) {
    const input = `{workspaceRoot}/${dir}/**/*.{c,h}`;
    if (!inputs.includes(input)) problems.push(`${STORIES}:1: ui-layers: test-host lacks the input ${input}`);
  }
  return problems;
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

/** Runs clang over `source` for `file`; the problems it reports. A run that fails and gives no error to judge it by is a problem too. */
async function clang(flags, source, file, layer, layerOf) {
  const all = ['-std=c11', ...INCLUDE_DIRS.flatMap((d) => ['-I', join(root, d)]), ...flags, source];
  try {
    return { found: [], out: (await run(args.cc, all, { maxBuffer: 1 << 24 })).stdout };
  } catch (error) {
    if (error.code === 'ENOENT')
      throw new Error(`ui-layers needs clang: ${args.cc} is not there. Install clang, or pass --cc PATH.`, {
        cause: error,
      });
    const stderr = String(error.stderr);
    const found = [];
    let judged = false;
    for (const line of stderr.split('\n')) {
      const m = REFUSED.exec(line);
      if (!m) {
        if (!line.includes('error:')) continue;
        judged = true;
        const hint = layer.name === 'screen' ? ` Instead: ${layer.instead}.` : '';
        found.push(`${line.replaceAll(`${root}/`, '')}${hint}`);
        continue;
      }
      judged = true;
      const where = relative(root, resolve(root, m[1]));
      const include = m[3];
      if (EXCEPTIONS.some((e) => e.file === where && e.include === include)) continue;
      const to = layerOfInclude(layerOf, where, include) ?? 'no';
      found.push(
        `${where}:${m[2]}: ui-layers: the ${layer.name} layer includes ${include} (${to} layer). Instead: ${layer.instead}.`,
      );
    }
    // clang exits 1 for what it reports; a signal, another status or silence means the file was not checked
    if (!judged || error.signal || error.code !== 1)
      found.push(
        `${file}:1: ui-layers: clang did not check this file (${error.signal ?? `exit ${error.code}`}): ${stderr.trim().slice(-300) || 'no output'}`,
      );
    return { found, out: null };
  }
}

async function check(file, layer, map, stub, layerOf) {
  const source = file.endsWith('.c') ? join(root, file) : stub;
  if (source === stub) writeFileSync(stub, `#include "${join(root, file)}"\n`);
  const modules = ['-fmodules-decluse', `-fmodule-map-file=${map}`, `-fmodule-name=${layer.name}`].flatMap((f) => [
    '-Xclang',
    f,
  ]);
  const { found, out } = await clang(['-MM', ...modules], source, file, layer, layerOf);
  // a call or a name that the file's own includes do not declare: only a parse shows it
  if (layer.name === 'screen') {
    const parse = ['-fsyntax-only', '-Werror=implicit-function-declaration'];
    found.push(...(await clang(parse, source, file, layer, layerOf)).found);
  }
  if (out === null) return found;
  // a repository header that no layer names would be let through by Clang
  return found.concat(
    out
      .replace(/^[^:]*:/, '')
      .split(/[\s\\]+/)
      .filter(Boolean)
      .map((f) => relative(root, resolve(f)))
      .filter((f) => !f.startsWith('..') && f !== file && !layerOf.has(f))
      .map(
        (f) =>
          `${file}:1: ui-layers: the ${layer.name} layer includes ${f}, which no layer names. Instead: ${layer.name === 'screen' ? layer.instead : 'add it to tools/lint/ui-layers/map.mjs'}.`,
      ),
  );
}

const layerOf = assign();
const temp = mkdtempSync(join(tmpdir(), 'ui-layers-'));
try {
  const map = join(temp, 'ui.modulemap');
  writeFileSync(map, moduleMap(layerOf));
  const queue = [...layerOf].filter(([, name]) => !LAYERS.find((l) => l.name === name).unchecked);
  const found = new Set(listProblems(layerOf));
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
