// The files of each device: its device file, its `<stem>-*` companions (LED map, peer file) and its ports. A device with no acceptance cell
// (no `[acceptance]` table) runs no device test and has no prebuilt images: the one rule, `acceptanceCells` below. Device-test keys leave out the files of every other device
// (device-test-keys.mjs, patchkit-key.mjs): an edit of them cannot change a run on this device.
import { readdirSync, readFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { once } from './graph-build.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

const parseDevices = (files, texts) =>
  files.flatMap((file, i) => {
    const t = parse(texts[i]);
    if (!t.device?.short) return [];
    return [
      {
        short: t.device.short,
        stem: basename(file, '.toml'),
        cell: Boolean(t.acceptance?.firmware),
        dsp: t.capabilities?.dsp === 'sharc',
        data: t,
      },
    ];
  });

// The parsed devices per workspace root, valid while the names and texts of `devices/*.toml` are those it was parsed from. The Nx daemon keeps this
// process alive across graph builds: a stale entry is never served. A graph build reads the device files once (graph-build.mjs); each call outside
// one re-reads them (cheap next to the parse) and compares their text, not their mtimes. A root without a `devices/` folder has no devices.
const parsed = new Map();
const devices = (workspaceRoot) =>
  once(`devices\0${workspaceRoot}`, () => {
    let names;
    try {
      names = readdirSync(join(workspaceRoot, 'devices'));
    } catch (e) {
      if (e.code === 'ENOENT') return [];
      throw e;
    }
    const files = names
      .filter((n) => n.endsWith('.toml') && !n.startsWith('.'))
      .toSorted()
      .map((n) => `devices/${n}`);
    const texts = files.map((f) => readFileSync(join(workspaceRoot, f), 'utf8'));
    const stamp = files.map((f, i) => `${f}\0${texts[i]}`).join('\0\0');
    const hit = parsed.get(workspaceRoot);
    if (hit?.stamp === stamp) return hit.list;
    const list = parseDevices(files, texts);
    parsed.set(workspaceRoot, { stamp, list });
    return list;
  });
const globsOf = ({ stem, short }) => [
  `devices/${stem}.toml`,
  `devices/**/${stem}-*.toml`,
  `ports/${short}-*/**/*.toml`,
];

/** The names of the patch sets of all device files (`[patch_sets]`), sorted. */
export const patchSetNames = (workspaceRoot = root) =>
  [...new Set(devices(workspaceRoot).flatMap((d) => Object.keys(d.data.patch_sets ?? {})))].toSorted();
/** The file stems of the device files (`devices/<stem>.toml`), sorted: the one name of a device file that its profile digest carries. */
export const deviceStems = (workspaceRoot = root) => devices(workspaceRoot).map((d) => d.stem);
/** The short ids of the device files. */
export const deviceShorts = (workspaceRoot = root) => devices(workspaceRoot).map((d) => d.short);
/**
 * The acceptance cells, one per device with `[acceptance] firmware` (the one definition of "has prebuilt images"): `{ dev, ver, syx, ready, samples }`.
 * `syx` is the filename of the `[[firmware]]` of that version; `ready` is `[acceptance] ready_dir` (repo-relative) or undefined when the device has
 * no snapshot and boots cold; `samples` is `[acceptance] sample_card`.
 */
export const acceptanceCells = (workspaceRoot = root) =>
  devices(workspaceRoot)
    .filter((d) => d.cell)
    .map(({ short, data }) => {
      const ver = data.acceptance.firmware;
      const syx = data.firmware?.find((f) => f.version === ver)?.filename;
      if (!syx)
        throw new Error(`devices/${short}: [acceptance] firmware ${ver} is not a [[firmware]] version with a filename`);
      return { dev: short, ver, syx, ready: data.acceptance.ready_dir, samples: Boolean(data.acceptance.sample_card) };
    });
/** The short ids of the devices with an acceptance cell: the ones a device test runs on. */
export const cellShorts = (workspaceRoot = root) =>
  devices(workspaceRoot)
    .filter((d) => d.cell)
    .map((d) => d.short);
/** The short ids of the devices without a SHARC DSP (`[capabilities] dsp = "none"`): their daemon is the build without a core. */
export const noDspShorts = (workspaceRoot = root) =>
  devices(workspaceRoot)
    .filter((d) => !d.dsp)
    .map((d) => d.short);
const valueAt = (data, path) => path.split('.').reduce((v, k) => v?.[k], data);
/**
 * The short ids of the devices whose device-data value at the dotted `path` (`capabilities.dsp`) matches: `is` (a string equal to the value) or
 * `contains` (a string that is an element of the list value, as `patch_sets.emulator` holds `core/health`). Exactly one of the two, a string; `path` must be a
 * string and exist in at least one device file, and at least one device must match: an error names the selector and `owner` (the record's file).
 */
export const deviceShortsWhere = (selector, workspaceRoot = root, owner = 'a runtimeAcceptance record') => {
  const { where: path, is, contains } = selector;
  const text = JSON.stringify(selector);
  if (typeof path !== 'string') throw new Error(`${owner}: selector ${text} needs a string \`where\``);
  if (is === undefined && contains === undefined)
    throw new Error(`${owner}: selector ${text} needs a string \`is\` or \`contains\``);
  if (is !== undefined && contains !== undefined)
    throw new Error(`${owner}: selector ${text} names both \`is\` and \`contains\`: use one`);
  const form = is !== undefined ? 'is' : 'contains';
  if (typeof (is ?? contains) !== 'string') throw new Error(`${owner}: selector ${text} needs a string \`${form}\``);
  const all = devices(workspaceRoot);
  if (!all.some((d) => valueAt(d.data, path) !== undefined))
    throw new Error(`${owner}: selector ${text} names a path that no devices/*.toml has`);
  const matches = (value) => (is !== undefined ? value === is : Array.isArray(value) && value.includes(contains));
  const hit = all.filter((d) => matches(valueAt(d.data, path))).map((d) => d.short);
  if (!hit.length) throw new Error(`${owner}: selector ${text} matches no device`);
  return hit;
};
/** Repository-relative globs of the files of the device `short`. */
export const filesOf = (short, workspaceRoot = root) => {
  const own = devices(workspaceRoot).find((d) => d.short === short);
  if (!own) throw new Error(`no device file with short = "${short}"`);
  return globsOf(own);
};
/** Globs of the files of every device except `short`. */
export const otherFiles = (short, workspaceRoot = root) =>
  devices(workspaceRoot)
    .filter((d) => d.short !== short)
    .flatMap(globsOf);
/** The shorts of every device except `short`. */
export const otherShorts = (short, workspaceRoot = root) =>
  devices(workspaceRoot)
    .filter((d) => d.short !== short)
    .map((d) => d.short);
/** Globs of the files of the devices without a cell: no device test runs on them. */
export const nonCellGlobs = (workspaceRoot = root) =>
  devices(workspaceRoot)
    .filter((d) => !d.cell)
    .flatMap(globsOf);
/**
 * Input globs of the device profile and its companions (`devices/<stem>.toml`, `devices/**\/<stem>-*.toml`: the LED map) of the devices `shorts`: the
 * files that the catch-all `devices/*.toml` covers, narrowed to the devices a target can test. Ports files are no part of it.
 */
export const profileFilesOf = (shorts, workspaceRoot = root) =>
  devices(workspaceRoot)
    .filter((d) => shorts.includes(d.short))
    .flatMap((d) => globsOf(d).slice(0, 2));
/** The device shorts that have a SHARC DSP (`[capabilities] dsp = "sharc"`): the ones a SHARC rig can run. */
export const sharcShorts = (workspaceRoot = root) =>
  devices(workspaceRoot)
    .filter((d) => d.dsp)
    .map((d) => d.short);
/** The device shorts with a sample card in their acceptance cell (`[acceptance] sample_card = true`): the ones a card-fed sweep can run. */
export const sampleCardShorts = (workspaceRoot = root) =>
  devices(workspaceRoot)
    .filter((d) => d.data.acceptance?.sample_card === true)
    .map((d) => d.short);
