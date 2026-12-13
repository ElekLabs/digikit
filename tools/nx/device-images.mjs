// Writes dist/bytes/images.sha256: `<device>-<version> <set> image <sha256> plan <sha256> addrmap <sha256>` for the image, the plan and the address map that `patchkit apply` makes from each
// acceptance stock firmware (CELLS of device-inputs.mjs) with each patch set of its device profile (devices/*.toml). This is the
// code path the daemon takes at boot (patchkit Library, Registry and apply::apply). The same lines of each device go to
// dist/bytes/images-<device>.sha256: the device tasks of a narrow key hash the file of their own device and not the patchkit binary:
// a patchkit edit that leaves every packed image byte alone changes no key, and an edit for one device changes no key of another. A missing firmware
// file writes no line for it. Lines `roots:<id>` are the static `--modules` sets of tests/regression/runtime/image-roots.json (the tasks hash the firmware itself in device-inputs.mjs).
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sha256File } from './digest.mjs';
import { CELLS, syxPath } from './device-inputs.mjs';
import { imageJobs } from './image-jobs.mjs';
import { deviceStems } from './device-files.mjs';
import { profileDigest } from './device-tables.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const pk = join(root, 'dist/patchkit/patchkit');
const scratch = mkdtempSync(join(tmpdir(), 'digi-images-'));
const run = promisify(execFile);
const devices = new Set(CELLS.filter((cell) => existsSync(syxPath(cell))).map(({ dev }) => dev));
const jobs = imageJobs(root).filter(({ cell }) => devices.has(cell.dev));
rmSync(join(root, 'dist/bytes/images'), { recursive: true, force: true });
for (const dev of devices) mkdirSync(join(root, 'dist/bytes/images', dev), { recursive: true });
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
        const args = [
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
        await run(pk, args, { cwd: root });
        if (keep) writeFileSync(`${base}.roots.json`, `${JSON.stringify(roots)}\n`);
        // The info table of a patch set's image, as text for the host assembly tests (runtime/core, `test-assembly`)
        if (!keep) {
          const parsed = JSON.parse(readFileSync(plan, 'utf8'));
          writeInfo(cell.dev, label, parsed.info ?? []);
          writeTables(cell.dev, label, parsed.tables ?? []);
        }
        const sha = sha256File;
        lines[index] = `${cell.dev}-${cell.ver} ${label} image ${sha(out)} plan ${sha(plan)} addrmap ${sha(addrmap)}`;
      }
    }),
  );
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
mkdirSync(join(root, 'dist/bytes'), { recursive: true });
writeFileSync(join(root, 'dist/bytes/images.sha256'), `${lines.join('\n')}\n`);
// One file per device with a cell: the key of a device half hashes only its own device (device-test-keys.mjs).
for (const name of readdirSync(join(root, 'dist/bytes')))
  if (/^images-.*\.sha256$/.test(name)) rmSync(join(root, 'dist/bytes', name));
for (const dev of devices) {
  const own = lines.filter((_, index) => jobs[index].cell.dev === dev);
  writeFileSync(join(root, `dist/bytes/images-${dev}.sha256`), own.map((line) => `${line}\n`).join(''));
}
// What a narrow key holds instead of the whole device file and of every image of the device (docs/TESTING.md "Patch sets in keys and selection"):
// - images-<device>-set-<set>.sha256: that set's line and its members (a test that boots or reads the set; `patchSets` of its record);
// - images-<device>-roots.sha256: the `roots:<id>` lines (the static `--modules` sets);
// - images-<stem>-profile.sha256: the digest of every table of devices/<stem>.toml but patch_sets (device-tables.mjs `profileDigest`).
// They match the declared `images-*.sha256` outputs, so a cache replay restores them and a key that holds them hashes their content.
for (const dev of devices) {
  const own = jobs.map((job, index) => ({ job, line: lines[index] })).filter(({ job }) => job.cell.dev === dev);
  for (const { job, line } of own.filter(({ job }) => !job.label.startsWith('roots:')))
    writeFileSync(
      join(root, `dist/bytes/images-${dev}-set-${job.label}.sha256`),
      `${line}\nmembers ${(job.members ?? []).join(' ')}\n`,
    );
  writeFileSync(
    join(root, `dist/bytes/images-${dev}-roots.sha256`),
    own
      .filter(({ job }) => job.label.startsWith('roots:'))
      .map(({ line }) => `${line}\n`)
      .join(''),
  );
}
for (const stem of deviceStems(root))
  writeFileSync(
    join(root, `dist/bytes/images-${stem}-profile.sha256`),
    `${profileDigest(readFileSync(join(root, `devices/${stem}.toml`), 'utf8'))}\n`,
  );
