// `node tools/nx/device-images.mjs --device DEV` writes the images of one device: `<device>-<version> <set> image <sha256> plan <sha256> addrmap <sha256>` for the image,
// the plan and the address map that `patchkit apply` makes from the acceptance stock firmware (CELLS of device-inputs.mjs) of DEV with each patch set of its
// device profile (devices/*.toml) and each static root set. This is the code path the daemon takes at boot (patchkit Library, Registry and apply::apply). The
// lines go to dist/bytes/images-<device>.sha256: the device tasks of a narrow key hash the file of their own device and not the patchkit binary: a patchkit edit that
// leaves every packed image byte alone changes no key, and an edit for one device changes no key of another. A missing firmware file writes no line for it.
// Lines `roots:<id>` are the static `--modules` sets of tests/regression/runtime/image-roots.json (the tasks hash the firmware itself in device-inputs.mjs).
// `--merge` writes dist/bytes/images.sha256, the lines of every device in the order of the device files, from the files the per-device runs wrote.
// One target per device (`device-images--<device>`, device-image-targets.mjs) and the merge as `device-images`. The profile digests are device-profiles.mjs.
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sha256File } from './digest.mjs';
import { CELLS, syxPath } from './device-inputs.mjs';
import { imageJobs } from './image-jobs.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const bytes = join(root, 'dist/bytes');
const run = promisify(execFile);
const args = process.argv.slice(2);
const device = args.includes('--device') ? args[args.indexOf('--device') + 1] : undefined;
const merge = args.includes('--merge');
if (merge === Boolean(device)) {
  console.error('usage: node tools/nx/device-images.mjs --device DEV | --merge');
  process.exit(2);
}

/** The digest files of one device: its lines, one per set and the static root sets (what a narrow key holds, docs/TESTING.md "Patch sets in keys and selection"). */
const ownFiles = (dev) =>
  existsSync(bytes)
    ? readdirSync(bytes).filter(
        (name) =>
          name === `images-${dev}.sha256` ||
          name === `images-${dev}-roots.sha256` ||
          (name.startsWith(`images-${dev}-set-`) && name.endsWith('.sha256')),
      )
    : [];

/**
 * `dist/bytes/images/<device>/set-<set>.info`: one line per entry of the image's info table (`dkrt_info_table`): name, name hash, kind (0 data table, 1 slot
 * word), address and the words of a data entry, all but the name and kind in hex. The runtime's assembly test builds its `Platform::info` from it.
 */
const writeInfo = (dev, set, info) =>
  writeFileSync(
    join(root, 'dist/bytes/images', dev, `set-${set}.info`),
    info
      .map((e) =>
        [e.name, e.hash.toString(16), e.kind, e.addr.toString(16), ...e.words.map((w) => w.toString(16))].join(' '),
      )
      .join('\n') + '\n',
  );
/**
 * `dist/bytes/images/<device>/set-<set>.tables.json`: the platform tables of the image (the plan's `tables`): each descriptor as flashed, with the image bytes its columns span.
 * The runtime's assembly test binds them over a memory it builds from these bytes.
 */
const writeTables = (dev, set, tables) =>
  writeFileSync(join(root, 'dist/bytes/images', dev, `set-${set}.tables.json`), `${JSON.stringify(tables)}\n`);

/** `dist/bytes/images.sha256`: the lines of each device's file, in the order of the device files (the order the jobs have). */
const writeMerged = () => {
  const lines = [...new Set(CELLS.map(({ dev }) => dev))].flatMap((dev) => {
    const file = join(bytes, `images-${dev}.sha256`);
    return existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter(Boolean) : [];
  });
  mkdirSync(bytes, { recursive: true });
  writeFileSync(join(bytes, 'images.sha256'), `${lines.join('\n')}\n`);
};

const buildDevice = async (dev) => {
  const cells = CELLS.filter((cell) => cell.dev === dev);
  if (!cells.length) throw new Error(`no acceptance cell for device ${dev}`);
  // What an earlier run wrote for this device only: no other target writes these files.
  for (const name of ownFiles(dev)) rmSync(join(bytes, name));
  rmSync(join(root, 'dist/bytes/images', dev), { recursive: true, force: true });
  // A missing firmware file writes no line for it, and no file at all when it is the device's only one.
  const jobs = imageJobs(root).filter(({ cell }) => cell.dev === dev && existsSync(syxPath(cell)));
  if (!jobs.length) return;
  mkdirSync(join(root, 'dist/bytes/images', dev), { recursive: true });
  const scratch = mkdtempSync(join(tmpdir(), `digi-images-${dev}-`));
  const pk = join(root, 'dist/patchkit/patchkit');
  // The jobs only read; four at a time keep the machine usable. Lines keep the order of the jobs.
  const lines = Array.from({ length: jobs.length }, () => '');
  let next = 0;
  try {
    await Promise.all(
      Array.from({ length: 4 }, async () => {
        while (next < jobs.length) {
          const index = next++;
          const { cell, label, select, keep, roots } = jobs[index];
          const base = keep ?? join(scratch, `${cell.dev}-${label.replace(':', '-')}`);
          const out = `${base}.syx`;
          const plan = `${base}.plan.json`;
          const addrmap = `${base}.addrmap.json`;
          // the plan and the address map are what tests/regression/runtime/runtime-plan.ts reads (offline image preparation)
          const apply = [
            pk,
            '--root',
            root,
            'apply',
            '--firmware',
            syxPath(cell),
            ...select,
            // the images are booted in the emulator; the flash sets (`device` and `device-*`, which the Firmware page offers) keep the container cap
            ...(label === 'device' || label.startsWith('device-') ? [] : ['--no-flash-cap']),
            '-o',
            out,
            '--plan',
            plan,
            '--addrmap',
            addrmap,
          ];
          const [file, ...rest] = apply;
          await run(file, rest, { cwd: root });
          if (keep) writeFileSync(`${base}.roots.json`, `${JSON.stringify(roots)}\n`);
          // The info table of a patch set's image, as text for the host assembly tests (runtime/core, `test-assembly`)
          if (!keep) {
            const parsed = JSON.parse(readFileSync(plan, 'utf8'));
            writeInfo(cell.dev, label, parsed.info ?? []);
            writeTables(cell.dev, label, parsed.tables ?? []);
          }
          lines[index] =
            `${cell.dev}-${cell.ver} ${label} image ${sha256File(out)} plan ${sha256File(plan)} addrmap ${sha256File(addrmap)}`;
        }
      }),
    );
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
  mkdirSync(bytes, { recursive: true });
  writeFileSync(join(bytes, `images-${dev}.sha256`), lines.map((line) => `${line}\n`).join(''));
  // What a narrow key holds instead of the whole device file and of every image of the device (docs/TESTING.md "Patch sets in keys and selection"):
  // - images-<device>-set-<set>.sha256: that set's line and its members (a test that boots or reads the set; `patchSets` of its record);
  // - images-<device>-roots.sha256: the `roots:<id>` lines (the static `--modules` sets).
  // They match the declared outputs, so a cache replay restores them and a key that holds them hashes their content.
  const own = jobs.map((job, index) => ({ job, line: lines[index] }));
  for (const { job, line } of own.filter(({ job }) => !job.label.startsWith('roots:')))
    writeFileSync(
      join(bytes, `images-${dev}-set-${job.label}.sha256`),
      `${line}\nmembers ${(job.members ?? []).join(' ')}\n`,
    );
  writeFileSync(
    join(bytes, `images-${dev}-roots.sha256`),
    own
      .filter(({ job }) => job.label.startsWith('roots:'))
      .map(({ line }) => `${line}\n`)
      .join(''),
  );
};

if (merge) writeMerged();
else await buildDevice(device);
