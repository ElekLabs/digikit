import path from 'node:path';
import { registry } from '@digi/devices/node';
import { moduleManifests, type ModuleManifest } from '../emulator/module-manifests.ts';
import { FIRMWARE } from '../emulator/devices.ts';
import type { Device } from '../firmware-inputs.ts';
import { parseDevArgs, USAGE, type DevArgs } from './args.ts';
import { realIo } from './io.ts';
import { stopKept } from './kept.ts';
import { MENU_PRESET, modulePreset, resolveModuleId, type Preset } from './presets.ts';
import { describe, type DeviceReport } from './report.ts';
import { defaultShotRoot, type DevRequest } from './request.ts';
import { runDevice, type DevIo } from './run.ts';
import { loadKeys } from './steps.ts';
import { realPreludeIo, runPrelude } from './prelude.ts';
import { realTestRunIo, runTest, type TestRunIo } from './test-run.ts';
import { watchDirs, watchLoop } from './watch.ts';
import { errorText } from '@digi/error-text';
import { failed } from '@digi/dk-session';

/** What the command line does to the world; the tests give fakes. */
export interface CliDeps {
  io: DevIo;
  /** Build what dk:dev starts from (skipped when nothing it builds from changed). */
  prelude(): Promise<void>;
  /** The effects of `--test`. */
  testIo: TestRunIo;
  manifests(): ReadonlyMap<string, ModuleManifest>;
  out(line: string): void;
  err(line: string): void;
  /** Serve the live browser faceplate of the daemon in RUNDIR until interrupted. */
  faceplate(runDir: string): Promise<void>;
  /** Watch DIRS for edits. */
  watch(dirs: string[], onChange: () => void): () => void;
  /** Ends `--watch` (Ctrl-C). */
  signal: AbortSignal;
}

function requestsOf(args: DevArgs, deps: CliDeps): { requests: DevRequest[]; keys: string | undefined } {
  const known = new Set<string>(Object.keys(FIRMWARE).filter((d) => registry().ids.includes(d)));
  for (const d of args.devices)
    if (!known.has(d)) throw new Error(`unknown device ${JSON.stringify(d)} (one of ${[...known].join(', ')})`);
  let preset: Preset | undefined;
  if (args.preset === 'menu') preset = MENU_PRESET;
  else if (args.preset?.startsWith('module:')) {
    const name = args.preset.slice('module:'.length);
    if (!name) throw new Error('--module needs a module id or leaf alias');
    const device = args.devices[0] as Device;
    // a stop needs only the id: the manifest may be gone
    if (args.stop)
      preset = {
        request: { target: 'emulator', store: [`${resolveModuleId(name, deps.manifests(), true)}*`], trace: false },
        keys: '',
      };
    else preset = modulePreset(name, device, deps.io.patchSets(device), deps.manifests()).preset;
  }
  if (preset?.only && args.devices.some((d) => d !== preset.only))
    throw new Error(`this preset is written for ${preset.only}`);
  const base = preset?.request ?? { target: args.target!, store: args.store, trace: args.trace };
  const requests = args.devices.map((device) => ({ ...base, device: device as Device }));
  return { requests, keys: preset ? preset.keys : args.keys };
}

/** The module folders a request watches: everything it loads and everything that module requires. */
function watchedDirs(requests: DevRequest[], deps: CliDeps): string[] {
  const dirs = new Set<string>();
  for (const r of requests) {
    const sets = deps.io.patchSets(r.device);
    const roots = [
      ...(sets[r.target] ?? r.target.split(',')),
      ...r.store.map((s) => s.replace(/\*+$/, '')).filter((s) => !/^(file|synth):/.test(s)),
    ];
    for (const id of deps.io.closure(roots)) dirs.add(deps.io.manifest(id).dir);
  }
  return [...dirs];
}

/** `dk:dev`: build, reload a kept emulator, press the keys, report. Returns the exit code. */
export async function main(argv: string[], deps: CliDeps = realDeps()): Promise<number> {
  if (argv.includes('--help') || argv.includes('-h')) {
    deps.out(USAGE);
    return 0;
  }
  try {
    const args = parseDevArgs(argv);
    if (args.test !== undefined)
      return await runTest(
        { file: args.test, device: args.devices[0]!, stop: args.stop, expect: args.expect },
        deps.testIo,
      );
    const { requests, keys } = requestsOf(args, deps);
    if (args.stop) {
      for (const request of requests) {
        const stopped = await stopKept(request, deps.io);
        if (stopped.length)
          for (const dir of stopped) deps.out(`${request.device}: daemon stopped (${path.basename(dir)})`);
        else deps.out(`${request.device}: no daemon for ${request.target}`);
      }
      return 0;
    }
    await deps.prelude();
    const steps = [...loadKeys(keys), ...(args.preset && args.keys ? loadKeys(args.keys) : [])];
    const out = args.out ? path.resolve(args.out) : defaultShotRoot();
    const reports: DeviceReport[] = [];
    const round = async () => {
      reports.length = 0;
      for (const request of requests) {
        const report = await runDevice(
          request,
          {
            boot: args.boot,
            requireFresh: args.requireFresh,
            steps,
            out,
            expect: args.expect,
            dsp: args.dsp,
            why: args.why,
          },
          deps.io,
        );
        reports.push(report);
        deps.out(args.json ? JSON.stringify(report) : describe(report));
      }
    };
    if (args.watch) {
      deps.err('dk:dev: watching; Ctrl-C ends the loop and the emulator');
      await watchLoop({
        run: round,
        onError: (error) => deps.err(`dk:dev: ${errorText(error)}`),
        watch: (onChange) => deps.watch(watchedDirs(requests, deps), onChange),
        signal: deps.signal,
      });
      for (const request of requests) await stopKept(request, deps.io);
      return 0;
    }
    await round();
    // the exit code: an error in the log of a call that the caller did not expect (the rule of the log check)
    const unlogged = reports.filter((r) => failed(r.log));
    const code = unlogged.length ? 1 : 0;
    if (unlogged.length) {
      deps.err(
        `dk:dev: the runtime's log has ${unlogged.reduce((n, r) => n + r.log.failing.length, 0)} unexpected error(s) (${unlogged.map((r) => r.device).join(', ')}); --expect-log KIND names an expected one`,
      );
    }
    if (args.panel) {
      deps.err('Opening the live faceplate; Ctrl-C stops the browser server and keeps the emulator.');
      await deps.faceplate(reports[0]!.runDir);
    }
    return code;
  } catch (error) {
    deps.err(`dk:dev: ${errorText(error)}`);
    return 2;
  }
}

function realDeps(): CliDeps {
  // Ctrl-C ends a watch or the faceplate; during a plain call it keeps its default (the process ends)
  const controller = new AbortController();
  const interruptible = () => void process.once('SIGINT', () => controller.abort());
  return {
    io: realIo(),
    prelude: () => runPrelude(realPreludeIo(), process.env.DK_DEV_PRELUDE === 'full'),
    testIo: realTestRunIo(),
    manifests: () => moduleManifests(),
    out: (line) => console.log(line),
    err: (line) => console.error(line),
    faceplate: async (runDir) => {
      interruptible();
      const { serveFaceplate } = await import('./faceplate.ts');
      await serveFaceplate(runDir, controller.signal);
    },
    watch: (dirs, onChange) => {
      interruptible();
      return watchDirs(dirs, onChange);
    },
    signal: controller.signal,
  };
}
