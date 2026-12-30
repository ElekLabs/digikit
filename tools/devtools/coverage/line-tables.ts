// The line tables of the modules that ran (`patchkit lines`), made when the directory has none: shared by the HTML report and the coverage map.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { linesFileOf } from './device-lines.ts';

const subdirsOf = (dir: string): string[] =>
  fs.existsSync(dir)
    ? fs
        .readdirSync(dir, { withFileTypes: true })
        .filter((e) => e.isDirectory())
        .map((e) => path.join(dir, e.name))
    : [];

/**
 * The plans of the images the device tests ran on, by the first 8 hex digits of the image's sha256. The recorder copies the plan of its image
 * beside the raw files (`ship-<8 hex digits>.plan.json`, `recorded`: the directories of the raw files): a run directory is reused or removed after
 * its session, so these come first. Otherwise an image is made ahead (`dist/bytes/images/<device>/<list>.plan.json`), or by a test that needs its
 * own module set: its plan lies in that session's directory (`dist/session-cache/<device>-<n>/` for a plain session, `<key>/<device>-<n>/` for a
 * keyed one, `runtime-<device>.plan.json`). A plan found twice for one image is the same image: the first is taken.
 */
export function planFiles(root: string, recorded: Iterable<string> = []): Map<string, string> {
  const found = new Map<string, string>();
  const cache = path.join(root, 'dist/session-cache');
  const dirs = [
    ...recorded,
    ...subdirsOf(path.join(root, 'dist/bytes/images')),
    ...subdirsOf(cache),
    ...subdirsOf(cache).flatMap(subdirsOf),
  ];
  for (const dir of dirs)
    for (const f of fs.readdirSync(dir).filter((n) => n.endsWith('.plan.json'))) {
      const file = path.join(dir, f);
      const sha = (JSON.parse(fs.readFileSync(file, 'utf8')) as { output?: { syx_sha256?: string } }).output
        ?.syx_sha256;
      if (sha && !found.has(sha.slice(0, 8))) found.set(sha.slice(0, 8), file);
    }
  return found;
}

/** A module's line table is stale when a map of that module was written after it: the module was built again, so the table's addresses may name other code. */
export function stale(table: string, module: string, maps: string): boolean {
  if (!fs.existsSync(table)) return true;
  const written = fs.statSync(table).mtimeMs;
  const leaf = `${module.split('/').at(-1)}.addrmap.json`;
  return subdirsOf(maps).some((dir) => {
    const map = path.join(dir, leaf);
    return fs.existsSync(map) && fs.statSync(map).mtimeMs > written;
  });
}

/** Writes `<linesDir>/<module>.lines.json` for each module without one (a runtime's name holds its image hash, so it never goes stale; a module's table is made again when a map of the module is newer). A module with no Rust or C object (assembly only) has none: its lines are missing from the report, which says so. */
export function ensureLineTables(
  root: string,
  linesDir: string,
  uses: Iterable<{ module: string; device: string }>,
  maps: string,
  recorded: Iterable<string> = [],
): void {
  fs.mkdirSync(linesDir, { recursive: true });
  const seen = new Set<string>();
  const missing = [...uses].filter(({ module, device }) => {
    const key = `${device}\0${module}`;
    if (seen.has(key)) return false;
    seen.add(key);
    const file = linesFileOf(linesDir, module, device);
    return module.startsWith('runtime-') ? !fs.existsSync(file) : stale(file, module, maps);
  });
  if (!missing.length) return;
  const patchkit = process.env.DIGI_PATCHKIT ?? path.join(root, 'dist/patchkit/patchkit');
  if (!fs.existsSync(patchkit)) throw new Error(`missing ${patchkit}: run nx run patchkit:cli`);
  const plans = planFiles(root, recorded);
  for (const { module, device } of missing) {
    const image = /^runtime-([0-9a-f]{8})$/.exec(module)?.[1];
    const plan = image ? plans.get(image) : undefined;
    const argv = image ? (plan ? ['lines', '--plan', plan] : []) : ['lines', module, '--device', device];
    const r = argv.length
      ? spawnSync(patchkit, ['--root', '.', ...argv, '--out', linesDir], { cwd: root, stdio: 'inherit' })
      : undefined;
    if (r?.status !== 0)
      console.warn(
        `coverage: no line table for ${module} (a patchkit older than this checkout fails on \`lines --device\` or gives tables that place nothing: build one with \`nx run patchkit:cli\` or set DIGI_PATCHKIT to it)`,
      );
  }
}
