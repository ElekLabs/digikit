import { parseArgs } from 'node:util';
import { parseExpect } from '@digi/dk-session';
import { EMULATOR_DSP_MODES, isEmulatorDsp, type EmulatorDsp } from '../emulator/dsp-mode.ts';
import { parseStore } from './request.ts';

/** `dk:dev` options, read. */
export interface DevArgs {
  /** A patch set or module ids; absent with a preset. */
  target?: string;
  devices: string[];
  keys?: string;
  store: string[];
  trace: boolean;
  out?: string;
  stop: boolean;
  json: boolean;
  watch: boolean;
  boot: boolean;
  /** Refuse when a daemon already answers in the run directory (a caller that must own its daemon). */
  requireFresh: boolean;
  /** `menu` or `module:ID`: a named view that sets the target, the store and the keys. */
  preset?: string;
  /** Open the live browser faceplate on the kept daemon (the presets do). */
  panel: boolean;
  /** `--expect-log KIND[,KIND]`: log kinds whose errors do not fail the call. */
  expect: Set<string>;
  /** `--test FILE`: run one device test file against the kept daemon of the device (a debugging path). */
  test?: string;
  /** `--dsp`: the emulator's DSP mode; absent means the default (`DEFAULT_DSP`, `link`) on a device with a DSP (SHARC or peer CPU). */
  dsp?: EmulatorDsp;
  /** `--why`: the reason for `--dsp sharc`. */
  why?: string;
}

export const USAGE = `usage: dk:dev TARGET [--device dn2[,dt2]] [--keys FILE|TEXT] [--store IDS [--trace]] [--out DIR] [--json] [--boot] [--require-fresh] [--watch] [--stop] [--expect-log KIND[,KIND]] [--dsp link|zero|sharc [--why TEXT]]
       dk:dev --menu | --module ID [--device dn2|dt2] [--keys FILE|TEXT] [--no-panel] [--stop]
       dk:dev --test FILE [--device ID] [--stop]
TARGET is a patch set of devices/<device>.toml (emulator) or module ids separated by commas: a core module of the emulator set means this runtime, any other module goes on
the card and is selected at boot. --keys is a script of tap:KEY, wait:MS, wait:EVENT, turn:ENC:BY and shot:NAME (each with *N), or a JSON list. --json prints the report as JSON. With a preset, --keys runs after the keys that open its view.
Every call reads the runtime's log: it prints each warning, error, crash record, refused module load and safe or core-only boot as one line, says what happened since the last call, saves the events to <out>/<device>/log.txt and exits 1 when the log has an error. --expect-log names a log kind (MOD_LOAD, SAFE, UPLOAD, ...) whose errors are expected.
--dsp sets the emulator's DSP mode; the default is link (no DSP code runs: no sound, no DSP crash, no DSP timing). sharc runs the real DSP, about three cores, and needs --why TEXT:
audio or PCM, a word the DSP writes, or a crash or timing of DSP code. zero has no DSP at all. On the Syntakt (a peer-CPU DSP) link and zero answer its mailbox without the peer program and sharc runs the peer program itself. --test runs the vitest of one device test file (path from the repository root) against the kept daemon of the device, which it starts the first time; a debugging path, a gate always starts a fresh daemon.`;

/** Read the command line of `dk:dev`; throws a usage error. */
export function parseDevArgs(argv: string[]): DevArgs {
  const { values, positionals } = parseArgs({
    args: argv,
    allowPositionals: true,
    options: {
      device: { type: 'string', default: 'dn2' },
      keys: { type: 'string' },
      store: { type: 'string' },
      trace: { type: 'boolean', default: false },
      out: { type: 'string' },
      stop: { type: 'boolean', default: false },
      json: { type: 'boolean', default: false },
      watch: { type: 'boolean', default: false },
      boot: { type: 'boolean', default: false },
      'require-fresh': { type: 'boolean', default: false },
      menu: { type: 'boolean', default: false },
      module: { type: 'string' },
      test: { type: 'string' },
      'expect-log': { type: 'string' },
      dsp: { type: 'string' },
      why: { type: 'string' },
      'no-panel': { type: 'boolean', default: false },
      help: { type: 'boolean', short: 'h', default: false }, // handled by the caller before parsing
    },
  });
  const presets = [values.menu && 'menu', values.module !== undefined && `module:${values.module}`].filter(
    Boolean,
  ) as string[];
  if (values.test !== undefined) {
    if (presets.length || positionals.length || values.store !== undefined || values.keys !== undefined || values.trace)
      throw new Error('--test takes a file and --device only');
    if (values.watch || values.boot) throw new Error('--test does not combine with --watch or --boot');
  }
  const dsp = values.dsp;
  if (dsp !== undefined && !isEmulatorDsp(dsp))
    throw new Error(`--dsp is one of ${EMULATOR_DSP_MODES.join(', ')}, got ${JSON.stringify(dsp)}`);
  if (values.test !== undefined && (dsp !== undefined || values.why !== undefined))
    throw new Error('--test takes no --dsp or --why: the test file declares its own mode');
  if (dsp === 'sharc' && !values.why?.trim())
    throw new Error(
      '--dsp sharc needs --why "TEXT": the SHARC DSP is slow and only for audio or PCM, a word the DSP writes, or a crash or timing of DSP code. Anything else runs on the default, link',
    );
  if (values.why !== undefined && dsp !== 'sharc') throw new Error('--why belongs to --dsp sharc');
  if (presets.length > 1) throw new Error('--menu and --module are alternatives');
  const preset = presets[0];
  if (preset && (positionals.length || values.store !== undefined || values.trace))
    throw new Error('a preset takes no target, --store or --trace');
  if (!preset && values.test === undefined && positionals.length !== 1) throw new Error(USAGE);
  if (!preset && values['no-panel']) throw new Error('--no-panel belongs to a preset');
  if (values.stop && (values.watch || values.boot)) throw new Error('--stop does not combine with --watch or --boot');
  const devices = values.device.split(',').filter(Boolean);
  if (!devices.length) throw new Error('--device names at least one device');
  if (preset && devices.length !== 1) throw new Error('a preset opens one device');
  if (values.test !== undefined && devices.length !== 1) throw new Error('--test runs on one device');
  return {
    target: positionals[0],
    devices,
    keys: values.keys,
    store: parseStore(values.store),
    trace: values.trace,
    out: values.out,
    stop: values.stop,
    json: values.json,
    watch: values.watch,
    boot: values.boot,
    requireFresh: values['require-fresh'],
    preset,
    panel: preset !== undefined && !values['no-panel'],
    expect: parseExpect(values['expect-log']),
    test: values.test,
    ...(dsp ? { dsp } : {}),
    ...(values.why ? { why: values.why.trim() } : {}),
  };
}
