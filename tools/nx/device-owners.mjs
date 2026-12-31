// The device facts the selection (device-selection.mjs), the cache keys and the gate checks share: the devices, the leaf targets of a
// device test file, the owning project of a file and the constants of config/gate.json.
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const DEVICES = ['dt2', 'dn2', 'st'];

const GATE = JSON.parse(
  readFileSync(join(resolve(dirname(fileURLToPath(import.meta.url)), '..', '..'), 'config/gate.json'), 'utf8'),
);
// The most device test files one gate run selects before it asks for `--wide`; also the most device test files that may import a file
// before it is a foundation (foundations.mjs).
export const FAN_OUT_LIMIT = GATE.fanOutLimit;
/** The globs of the shared product code: a change to it adds the basic device check. */
export const SHARED_GLOBS = GATE.shared;
/** The globs of the files that hold data of one device: a change to one runs the basic device check on every device. */
export const DEVICE_DATA = GATE.deviceData;
/** Folder (an owner or a suite) -> the globs of its product code that lies outside it. */
export const OWNER_PARTS = GATE.parts;
// The harness groups: `{ name, files, deviceCheck }`; foundations.mjs gives each check of `gate-device-check-basic` its files as inputs.
export const HARNESS_GROUPS = GATE.harnessGroups;

export const stemOf = (file) =>
  file
    .split('/')
    .at(-1)
    .replace(/\.device\.test\.ts$/, '');

/** The project with the deepest root containing `file` (a `.` root owns nothing), or undefined. `projects`: [{ name, root }]. */
export const ownerOf = (file, projects) => {
  let best;
  for (const p of projects) {
    if (p.root === undefined || p.root === '.' || p.root === '') continue;
    if (file !== p.root && !file.startsWith(`${p.root}/`)) continue;
    if (!best || p.root.length > best.root.length) best = p;
  }
  return best;
};

// The leaf targets of a record file, one per device: `<tier>--<file>--<dev>`, or `<tier>--<dev>` for a one-file project. The tier is the
// merge tier `test-device` or the full tier `test-device-full`.
export const leavesOf = (file, targets, tier = 'test-device') => {
  const have = new Set(targets);
  const stem = stemOf(file);
  return DEVICES.flatMap((dev) =>
    [`${tier}--${stem}--${dev}`, `${tier}--${dev}`].filter((t) => have.has(t)).slice(0, 1),
  );
};

/** The folder every conformance cell runs (device-tests.mjs `conformanceTarget`: the cell's key holds its import closure). */
export const CONFORMANCE_DIR = 'tests/conformance/';
