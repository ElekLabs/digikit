// What the PGO key and its resolution read from the environment and the tree: the pinned toolchain, the host triple, the generated SHARC cores
// of each training target and the ready inputs that name them. The Python tools (tools/emulator/digi_env.py) hold the same facts for the
// launchers; this is the TypeScript side of the PGO owner (tools/devtools/wb_pgo.mjs).
import { spawnSync } from 'node:child_process';
import { readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { acceptanceCells } from '../../nx/device-files.mjs';
import { sha256File } from '../../nx/digest.mjs';
import { DEFAULT_GENERATED, ROOT, TOOLCHAIN } from '../../nx/rust-env.mjs';

export { DEFAULT_GENERATED, ROOT, TOOLCHAIN };

/** The training targets with a profile: `dn2` (the desktop app), `dt2` and `both` (the coupled-run binary). A target without one builds plain. */
export const TARGETS = ['dn2', 'dt2', 'both'];
export const BOTH = 'both';

const DIGI_ENV = readFileSync(join(ROOT, 'tools/emulator/digi_env.py'), 'utf8');
/** The host triple of the PGO builds: tools/emulator/digi_env.py TRIPLE. */
export const TRIPLE = /^TRIPLE\s*=\s*"([^"]+)"/m.exec(DIGI_ENV)?.[1] ?? '';
if (!TRIPLE) throw new Error('pgo: no TRIPLE in tools/emulator/digi_env.py');

/** PGO runs on macOS arm64 only. */
export const supportedHost = () => process.platform === 'darwin' && process.arch === 'arm64';

export const toolchainDir = (env = process.env) =>
  join(env.RUSTUP_HOME || join(homedir(), '.rustup'), 'toolchains', `${TOOLCHAIN}-${TRIPLE}`);

export const rustcVersion = (env = process.env) =>
  spawnSync(join(toolchainDir(env), 'bin', 'rustc'), ['-vV'], { encoding: 'utf8' }).stdout;

/** The worktree's experiment output of a target: the hash cache and the train logs. */
export const stateDir = (device) => join(ROOT, 'out', 'native', 'pgo', device, TRIPLE);

const isDir = (path) => {
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
};

const GEN_INDEX = join(ROOT, 'out', 'native', 'gen-index.json');

/** The generated core registered for a packed DSP image (out/native/gen-index.json, by the image's sha256), or undefined. */
export const genForImage = (image) => {
  try {
    const found = JSON.parse(readFileSync(GEN_INDEX, 'utf8'))[sha256File(image)];
    return found && isDir(found) ? found : undefined;
  } catch {
    return undefined;
  }
};

/** The ready directory of a device (`[acceptance] ready_dir`, DIGI_EMU_READY_DIR[_<DEV>] overrides) and its DSP image. */
const readyImage = (device, env) => {
  const cell = acceptanceCells(ROOT).find((c) => c.dev === device);
  const override = env[device === 'dn2' ? 'DIGI_EMU_READY_DIR' : `DIGI_EMU_READY_DIR_${device.toUpperCase()}`];
  const dir = join(ROOT, override || cell?.ready || '');
  if (device === 'dn2' && env.DIGI_EMU_DSP_IMAGE) return env.DIGI_EMU_DSP_IMAGE;
  return join(dir, 'digi-audio-dn2-image.bin');
};

/** SHARC_GEN_DIR (relative to the repository root), else the DN2 default: the core of a dn2 training. */
export const generatedDir = (env = process.env) => {
  const configured = env.SHARC_GEN_DIR;
  if (!configured) return DEFAULT_GENERATED;
  return isAbsolute(configured) ? configured : join(ROOT, configured);
};

export class NoCore extends Error {}

/** The DT2 core: SHARC_GEN_DIR_DT2, else the one registered for the DT2 ready DSP image. */
export const secondGenerated = (env = process.env) =>
  env.SHARC_GEN_DIR_DT2 || genForImage(readyImage('dt2', env));

const NO_DT2_CORE =
  'no generated DT2 core registered for the DT2 DSP image (mise run perf:aot -- dt2 --card-image IMG, or set SHARC_GEN_DIR_DT2)';

/** The cores of `both`: [DN2 core, DT2 core]; throws NoCore when one is missing. */
export const bothGenerated = (env = process.env) => {
  const dn2 = genForImage(readyImage('dn2', env));
  const gen1 = env.SHARC_GEN_DIR_DN2 || env.SHARC_GEN_DIR || dn2 || DEFAULT_GENERATED;
  const gen2 = secondGenerated(env);
  if (!gen2) throw new NoCore(NO_DT2_CORE);
  for (const [name, gen] of [
    ['DN2', gen1],
    ['DT2', gen2],
  ])
    if (!isDir(gen)) throw new NoCore(`generated ${name} core not found: ${gen}`);
  return [gen1, gen2];
};

/** The generated core a profile of `device` is keyed with: the one resolution of training, lookup and builds (a pure lookup). */
export const deviceGenerated = (device, env = process.env) => {
  if (device === BOTH) return bothGenerated(env)[0];
  if (device === 'dt2') {
    const found = secondGenerated(env);
    if (!found) throw new NoCore(NO_DT2_CORE);
    return found;
  }
  return generatedDir(env);
};

/** Is there a DN2 reset-state fixture (made by `runtime_fixture.ts --state reset`)? Cheap: no hashing. */
export const resetFixturePresent = () => {
  try {
    const file = join(ROOT, 'out', 'fixtures', 'runtime', 'dn2-reset', 'provenance.json');
    return JSON.parse(readFileSync(file, 'utf8')).state === 'reset';
  } catch {
    return false;
  }
};
