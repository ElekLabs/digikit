#!/usr/bin/env node
// Glyph authoring without a device. ROOT is a design root (default sdk/design); NAME is a folder under ROOT/sets
// (default: default_set in design.toml). No command means dev, the live preview.
//
// --module DIR (check, json, dev) lays that module folder's glyphs/ over the set: its glyphs replace or add to the set's.
//
//     node packages/dkglyph/cli/glyphs.mjs check [ROOT] [--set NAME] [--module DIR]   errors, warnings, coverage; every set without --set; exit 1 on errors
//     node packages/dkglyph/cli/glyphs.mjs sheet [ROOT] [--set NAME] [-o PNG]   contact sheet, default out/glyphs/<set>.png
//     node packages/dkglyph/cli/glyphs.mjs json [ROOT] [--set NAME] [--module DIR]       the built set as JSON on stdout
//     node packages/dkglyph/cli/glyphs.mjs font data|files|json [ROOT] [--set NAME] [-o DIR|FILE]   the font metrics as the .inc data files (data writes them into DIR, files prints them as JSON) or as JSON (to FILE or stdout)
//     node packages/dkglyph/cli/glyphs.mjs dev [ROOT] [--set NAME] [--module DIR] [--no-open] [--port N]   Vite preview that reloads when a glyph file changes
import { execFile, spawn } from 'node:child_process';
import { mkdirSync, watch, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  checkSet,
  fontData,
  fontFilesOf,
  fontMetricsOf,
  glyphJsonOf,
  loadDesign,
  loadOverlay,
  loadSet,
  nodeSource,
  sheetPng,
} from '../src/index.ts';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const usage =
  'usage: node packages/dkglyph/cli/glyphs.mjs [dev] [ROOT] [--set NAME] [--module DIR] [--no-open] [--port N] (default command) | check [ROOT] [--set NAME] [--module DIR] | sheet [ROOT] [--set NAME] [-o PNG] | json [ROOT] [--set NAME] [--module DIR] | font data|files|json [ROOT] [--set NAME] [-o DIR|FILE]';

function fail(message) {
  console.error(`error: ${message}`);
  process.exit(1);
}

function usageError(message) {
  console.error(`error: ${message}\n${usage}`);
  process.exit(2);
}

function parseArgs(argv) {
  const flags = { open: true, port: undefined, out: undefined, set: undefined, module: undefined };
  const positional = [];
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === '--no-open') flags.open = false;
    else if (a === '--port') {
      const v = argv[++i];
      if (v === undefined || !/^\d+$/.test(v)) usageError('--port needs an integer');
      flags.port = Number(v);
    } else if (a === '--set') {
      const v = argv[++i];
      if (v === undefined) usageError('--set needs a set name');
      flags.set = v;
    } else if (a === '--module') {
      const v = argv[++i];
      if (v === undefined) usageError('--module needs a module folder');
      flags.module = path.resolve(v);
    } else if (a === '-o') {
      const v = argv[++i];
      if (v === undefined) usageError('-o needs a file name');
      flags.out = v;
    } else if (a.startsWith('-')) fail(`unknown option ${a}\n${usage}`);
    else positional.push(a);
  }
  return { flags, dir: path.resolve(positional[0] ?? path.join(root, 'sdk/design')) };
}

/** The design root and the chosen set name (the default set when none is given). */
function open(dir, name) {
  const design = loadDesign(dir, nodeSource);
  return { design, name: name ?? design.defaultSet };
}

/** The set, with the module's glyphs laid over it when a module folder is given. */
async function load(design, name, module) {
  const set = await loadSet(design, name);
  return module ? loadOverlay(set, module) : set;
}

function printReport(set, report) {
  for (const m of report.errors) console.log(`error: ${m.id}: ${m.text}`);
  for (const m of report.warnings) console.log(`warning: ${m.id}: ${m.text}`);
  for (const m of report.infos) console.log(`info: ${m.id}: ${m.text}`);
  const loaded = set.glyphs.filter((g) => g.rendered).length;
  console.log(
    `${set.name}: ${set.glyphs.length} glyph files, ${loaded} built, ${report.errors.length} errors, ${report.warnings.length} warnings`,
  );
  const other = report.missing.filter((id) => !report.missingV1.includes(id));
  console.log(
    `coverage: ${set.catalogue.length - report.missing.length} of ${set.catalogue.length} catalogue entries have a file`,
  );
  if (report.missingV1.length) console.log(`missing v1: ${report.missingV1.join(', ')}`);
  if (other.length) console.log(`missing: ${other.join(', ')}`);
}

async function check(dir, name, module) {
  const design = loadDesign(dir, nodeSource);
  let failed = false;
  for (const n of name ? [name] : design.sets) {
    const set = await load(design, n, module);
    const report = checkSet(set);
    printReport(set, report);
    if (report.errors.length) failed = true;
  }
  process.exit(failed ? 1 : 0);
}

async function sheet(dir, name, out) {
  const { design, name: n } = open(dir, name);
  const set = await loadSet(design, n);
  const file = path.resolve(out ?? path.join(root, 'out/glyphs', `${set.name}.png`));
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, sheetPng(set));
  console.log(`wrote ${path.relative(process.cwd(), file) || file}`);
}

async function json(dir, name, module) {
  process.stdout.write(JSON.stringify(await glyphJsonOf(nodeSource, dir, { set: name, module })));
}

async function font(dir, name, kind, out) {
  if (!['data', 'files', 'json'].includes(kind)) usageError('font needs data, files or json');
  if (kind === 'files') return emit(JSON.stringify(await fontFilesOf(nodeSource, dir, name)), out);
  const metrics = await fontMetricsOf(nodeSource, dir, name);
  if (kind === 'data') {
    if (!out) usageError('font data needs -o DIR');
    for (const [file, text] of Object.entries(fontData(metrics)))
      writeFileSync(path.join(path.resolve(out), file), text);
    return;
  }
  emit(JSON.stringify(metrics), out);
}

function emit(text, out) {
  if (out) writeFileSync(path.resolve(out), text);
  else process.stdout.write(text);
}

function openBrowser(url) {
  const [cmd, ...a] =
    process.platform === 'darwin'
      ? ['open', url]
      : process.platform === 'win32'
        ? ['cmd', '/c', 'start', '', url]
        : ['xdg-open', url];
  spawn(cmd, a, { stdio: 'ignore', detached: true })
    .on('error', () => {})
    .unref();
}

async function dev(dir, name, flags) {
  const { createServer } = await import('vite');
  // A fresh process per build: Node's ESM cache would keep stale helper modules.
  const build = () =>
    new Promise((resolve) => {
      execFile(
        process.execPath,
        [
          fileURLToPath(import.meta.url),
          'json',
          dir,
          '--set',
          name,
          ...(flags.module ? ['--module', flags.module] : []),
        ],
        { cwd: root, env: process.env, maxBuffer: 256 * 1024 * 1024 },
        (err, stdout, stderr) => {
          if (err) {
            const message = (stderr || err.message).trim();
            resolve(JSON.stringify({ error: message, errors: [{ id: '(set)', message }] }));
          } else resolve(stdout);
        },
      );
    });
  let cached;
  let pending;
  let generation = 0;
  const startBuild = () => {
    const started = generation;
    const p = build().then((body) => {
      if (started === generation) {
        cached = body;
        pending = undefined;
        return body;
      }
      // An edit arrived during the build: the result is stale, build again for the current generation.
      pending = startBuild();
      return pending;
    });
    return p;
  };
  const getBody = () => {
    if (cached !== undefined) return Promise.resolve(cached);
    pending ??= startBuild();
    return pending;
  };
  const plugin = {
    name: 'glyphs-dev',
    configureServer(server) {
      server.middlewares.use(async (req, res, next) => {
        if ((req.url ?? '').split('?')[0] !== '/set.json') return next();
        const body = await getBody();
        res.setHeader('content-type', 'application/json');
        res.setHeader('cache-control', 'no-store');
        res.end(body);
      });
      let timer;
      for (const watched of flags.module ? [dir, flags.module] : [dir])
        watch(watched, { recursive: true }, (_event, name) => {
          if (name && !/\.(mjs|toml)$/.test(name)) return;
          clearTimeout(timer);
          timer = setTimeout(() => {
            console.log(`changed: ${name ?? watched}`);
            generation += 1;
            cached = undefined;
            server.ws.send({ type: 'custom', event: 'glyphs:update', data: {} });
          }, 50);
        }).unref();
    },
  };
  const server = await createServer({
    root: path.join(root, 'packages/dkglyph/preview'),
    configFile: false,
    plugins: [plugin],
    server: { fs: { allow: [root] }, ...(flags.port ? { port: flags.port, strictPort: true } : {}) },
  });
  await server.listen();
  server.printUrls();
  const url = server.resolvedUrls?.local[0];
  if (flags.open && url) openBrowser(url);
}

const [command = 'dev', ...rest] = process.argv.slice(2);
const kind = command === 'font' ? rest.shift() : undefined;
const { flags, dir } = parseArgs(rest);
if (command === 'font') await font(dir, flags.set, kind, flags.out);
else if (command === 'check') await check(dir, flags.set, flags.module);
else if (command === 'sheet') await sheet(dir, flags.set, flags.out);
else if (command === 'json') await json(dir, flags.set, flags.module);
else if (command === 'dev') await dev(dir, open(dir, flags.set).name, flags);
else fail(`unknown command ${command}\n${usage}`);
