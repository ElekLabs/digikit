// The primary-device policy of the merge gate (docs/TESTING.md "Primary device"): a device test file the ownership step selects runs
// only the device runs of the primary device (`primaryDevice` in config/gate.json). Other device runs still run when
//   (a) the test does not list the primary device (a test of one other device): its own device runs stay;
//   (b) the change touches a device-specific input of another device (its generated port file, a ports/fw entry with `devices`
//       naming it): that device's device runs of the selected tests join (`extra`; a device file's own rule is in test-subset.mjs);
//   (c) the record sets `everyDevice: true` (it asserts behaviour that differs between devices);
//   --all-devices restores every device run. The device runs left out stay in the gate's "left to the full tier" line.
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { DEVICES } from './device-owners.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

/** The primary device short id from config/gate.json. */
export const primaryDevice = (root = ROOT) =>
  JSON.parse(readFileSync(join(root, 'config/gate.json'), 'utf8')).primaryDevice;


/** The device of a leaf target (`test-device--<file>--<dev>`), or undefined. */
export const deviceOfLeaf = (target) => DEVICES.find((d) => target.endsWith(`--${d}`));

/** `tests`: [{ targets, everyDevice, ... }]. Returns the tests with the targets the policy keeps (a test never loses all its device runs).
 * `extra`: devices whose device runs stay (rule b). `allDevices`: keep everything. The device runs it leaves out are named in `narrowed`. */
export const narrowToPrimary = (tests, { primary, extra = [], allDevices = false }) => {
  if (allDevices) return tests;
  const keep = new Set([primary, ...extra]);
  return tests.map((t) => {
    if (t.everyDevice || !t.targets.some((x) => deviceOfLeaf(x) === primary)) return t;
    const kept = t.targets.filter((x) => keep.has(deviceOfLeaf(x)));
    const left = t.targets.filter((x) => !kept.includes(x));
    return { ...t, targets: kept, ...(left.length ? { narrowed: left } : {}) };
  });
};

/** The conformance cells a breaking runtime-abi class adds (`project:test-conformance` ids), run on the primary device only: each becomes
 * its `test-conformance--<primary>` cell. Unchanged (both devices): a cell the change owns (`owned`), a change that touches the
 * device-specific input of another device (`extra`, rule b) and `allDevices`. */
export const breakingConformance = (ids, owned, { primary, extra = [], allDevices = false }) =>
  allDevices || extra.length ? ids : ids.map((id) => (owned.includes(id) ? id : `${id}--${primary}`));
