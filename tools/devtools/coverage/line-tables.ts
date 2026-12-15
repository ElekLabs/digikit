// The line tables of the modules that ran (`patchkit lines`), made when the directory has none: shared by the HTML report and the coverage map.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { linesFileOf } from './device-lines.ts';

/** The plans of the images the device tests ran on (`dist/bytes/images/<device>/<list>.plan.json`), by the first 8 hex digits of the image's sha256. */
const planFiles = (root: string) => {
  const found = new Map<string, string>();
  const images = path.join(root, 'dist/bytes/images');
  if (!fs.existsSync(images)) return found;
  for (const device of fs.readdirSync(images))
    for (const f of fs.readdirSync(path.join(images, device)).filter((n) => n.endsWith('.plan.json'))) {
      const file = path.join(images, device, f);
      const sha = (JSON.parse(fs.readFileSync(file, 'utf8')) as { output?: { syx_sha256?: string } }).output
        ?.syx_sha256;
      if (sha) found.set(sha.slice(0, 8), file);
    }
  return found;
};

/** Writes `<linesDir>/<module>.lines.json` for each module without one. A module with no Rust or C object (assembly only) has none: its lines are missing from the report, which says so. */
export function ensureLineTables(root: string, linesDir: string, modules: Iterable<string>): void {
  fs.mkdirSync(linesDir, { recursive: true });
  const missing = [...modules].filter((m) => !fs.existsSync(linesFileOf(linesDir, m)));
  if (!missing.length) return;
  const patchkit = process.env.DIGI_PATCHKIT ?? path.join(root, 'dist/patchkit/patchkit');
  if (!fs.existsSync(patchkit)) throw new Error(`missing ${patchkit}: run nx run patchkit:cli`);
  const plans = planFiles(root);
  for (const module of missing) {
    const image = /^runtime-([0-9a-f]{8})$/.exec(module)?.[1];
    const plan = image ? plans.get(image) : undefined;
    const argv = image ? (plan ? ['lines', '--plan', plan] : []) : ['lines', module];
    const r = argv.length
      ? spawnSync(patchkit, ['--root', '.', ...argv, '--out', linesDir], { cwd: root, stdio: 'inherit' })
      : undefined;
    if (r?.status !== 0) console.warn(`coverage: no line table for ${module}`);
  }
}
