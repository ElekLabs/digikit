// The primary device of the merge gate (docs/TESTING.md "Primary device").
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
