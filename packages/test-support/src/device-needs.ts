// What a device test needs, stated once in the test file (`export const needs = deviceNeeds({ ... })`). The Nx plugin reads the literal from the syntax tree
// (tools/nx/device-needs.mjs) and the harness uses the value at run time; `parseNeeds` is the one validator both call. Pure: no vitest import.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse as parseToml } from 'smol-toml';
import { selectDevices as selectDevicesWhere, type DeviceSelector, type Doc } from '../../devices/src/select.ts';
import { EMULATOR_DSP_MODES, type EmulatorDsp } from './emulator/dsp-mode.ts';
import { KNOWN_DEVICES, narrowToDigiDevice } from './digi-device.ts';
import type { Device } from './firmware-inputs.ts';

export type DeviceChoice =
  readonly Device[] | 'all' | { where: string; is: string } | { where: string; contains: string };

export interface DeviceNeedsSpec {
  /** What only the firmware shows: the reason this test runs on a device (text only: nothing reads it). */
  firmware?: string;
  devices?: DeviceChoice;
  dsp?: EmulatorDsp;
  modules?: readonly string[];
  /** Further projects under test, beside the folder's owner. */
  alsoTests?: readonly string[];
  patchSets?: readonly string[];
  patchModules?: readonly string[];
  aliases?: Readonly<Record<string, string>>;
  sources?: readonly string[];
  driverSubjects?: readonly string[];
  /** Loaded, not exercised: modules the test needs on the card that are not its module under test, each with the reason. */
  incidental?: readonly { module: string; reason: string }[];
  /** The test compiles at run time; its key keeps the SDK and the toolchain. */
  compiles?: true;
  everyDevice?: true;
  /** The test's key holds the plusdrive binary (it does not hash the card builder itself), dksample.wasm, dkprof.wasm or patchkit.wasm. */
  plusdrive?: true;
  dksampleWasm?: true;
  dkprofWasm?: true;
  patchkitWasm?: true;
}

export interface DeviceNeeds extends DeviceNeedsSpec {
  /** The devices this run covers: the choice (default dt2 and dn2) narrowed to `DIGI_DEVICE`. */
  readonly resolvedDevices: readonly Device[];
}

const DEVICE_DIR = fileURLToPath(new URL('../../../devices', import.meta.url));
/** The parsed `devices/*.toml` of the repository: what a selector reads when the caller gives no documents. */
const repoDeviceDocs = (): Doc[] =>
  readdirSync(DEVICE_DIR)
    .filter((n) => n.endsWith('.toml') && !n.startsWith('.'))
    .map((n) => parseToml(readFileSync(join(DEVICE_DIR, n), 'utf8')));

const DEFAULT_DEVICES: readonly Device[] = ['dt2', 'dn2'];
export const NEEDS_FIELDS = [
  'firmware',
  'devices',
  'dsp',
  'modules',
  'alsoTests',
  'patchSets',
  'patchModules',
  'aliases',
  'sources',
  'driverSubjects',
  'incidental',
  'compiles',
  'everyDevice',
  'plusdrive',
  'dksampleWasm',
  'dkprofWasm',
  'patchkitWasm',
];
const FLAGS = ['compiles', 'everyDevice', 'plusdrive', 'dksampleWasm', 'dkprofWasm', 'patchkitWasm'];
const LISTS = ['modules', 'alsoTests', 'patchSets', 'patchModules', 'sources', 'driverSubjects'] as const;

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);
const isText = (v: unknown): v is string => typeof v === 'string' && v.trim() !== '';

/** Checks `raw` as a DeviceNeedsSpec. Errors name `where` (the file) and the field. */
export function parseNeeds(raw: unknown, where: string): DeviceNeedsSpec {
  const fail = (field: string, why: string): never => {
    throw new Error(`${where}: deviceNeeds.${field} ${why}`);
  };
  if (!isObject(raw)) return fail('(argument)', 'must be an object');
  for (const key of Object.keys(raw)) if (!NEEDS_FIELDS.includes(key)) fail(key, 'is an unknown field');
  if (raw.firmware !== undefined && !isText(raw.firmware))
    fail('firmware', 'must be a text that says what only the firmware shows');
  if (raw.dsp !== undefined && !(EMULATOR_DSP_MODES as readonly string[]).includes(raw.dsp as string))
    fail('dsp', `must be one of ${EMULATOR_DSP_MODES.join(', ')}`);
  for (const key of LISTS) {
    const list = raw[key];
    if (list === undefined) continue;
    if (!Array.isArray(list) || !list.every(isText)) fail(key, 'must be a list of texts');
    if ((list as unknown[]).length === 0) fail(key, 'must not be empty (leave it out)');
    if (new Set(list as string[]).size !== (list as string[]).length) fail(key, 'must not repeat a name');
  }
  if (raw.aliases !== undefined) {
    if (!isObject(raw.aliases) || !Object.entries(raw.aliases).every(([k, v]) => isText(k) && isText(v)))
      fail('aliases', 'must be an object of texts');
    if (Object.keys(raw.aliases as object).length === 0) fail('aliases', 'must not be empty (leave it out)');
  }
  for (const key of FLAGS) if (raw[key] !== undefined && raw[key] !== true) fail(key, 'must be true (or left out)');
  if (raw.incidental !== undefined) {
    const list = raw.incidental;
    if (!Array.isArray(list) || list.length === 0) fail('incidental', 'must be a non-empty list of { module, reason }');
    for (const entry of list as unknown[])
      if (!isObject(entry) || !isText(entry.module) || !isText(entry.reason) || Object.keys(entry).length !== 2)
        fail('incidental', 'entries must be { module, reason }, both texts');
  }
  const devices = raw.devices;
  if (devices !== undefined && devices !== 'all') {
    if (Array.isArray(devices)) {
      if (devices.length === 0) fail('devices', 'must not be empty (leave it out)');
      if (!devices.every((d) => KNOWN_DEVICES.includes(d as Device)))
        fail('devices', `must name only ${KNOWN_DEVICES.join(', ')}`);
      if (new Set(devices).size !== devices.length) fail('devices', 'must not repeat a device');
    } else if (isObject(devices)) {
      const keys = Object.keys(devices).toSorted();
      const form = keys.join(',');
      if (!['is,where', 'contains,where'].includes(form) || !keys.every((k) => isText(devices[k])))
        fail('devices', 'selector must be { where, is } or { where, contains }, all texts');
    } else fail('devices', "must be a list of devices, 'all' or a selector");
  }
  const checked: unknown = raw;
  return checked as DeviceNeedsSpec;
}

/**
 * `parseNeeds` plus the devices of this run, frozen. A selector reads the device files: `docs` are their parsed documents
 * (default: the repository's `devices/*.toml`). `env` is `process.env` unless a test gives one: `DIGI_DEVICE` (dt2, dn2 or st) narrows the choice.
 */
export function deviceNeeds(
  spec: DeviceNeedsSpec,
  options: { docs?: readonly Doc[]; env?: Readonly<Record<string, string | undefined>>; where?: string } = {},
): DeviceNeeds {
  const where = options.where ?? 'deviceNeeds';
  parseNeeds(spec, where);
  const choice = spec.devices;
  let list: readonly Device[];
  if (choice === undefined) list = DEFAULT_DEVICES;
  else if (choice === 'all') list = KNOWN_DEVICES;
  else if (Array.isArray(choice)) list = choice as readonly Device[];
  else {
    list = selectDevicesWhere(options.docs ?? repoDeviceDocs(), choice as DeviceSelector, where) as Device[];
  }
  list = narrowToDigiDevice(list, options.env ?? process.env);
  const frozen = (v: unknown): unknown => {
    if (Array.isArray(v)) return Object.freeze(v.map(frozen));
    if (isObject(v)) return Object.freeze(Object.fromEntries(Object.entries(v).map(([k, x]) => [k, frozen(x)])));
    return v;
  };
  return Object.freeze({ ...(frozen(spec) as DeviceNeedsSpec), resolvedDevices: Object.freeze([...list]) });
}
