// Runs the workload of a training on the instrumented binary and checks its gates. Each process writes its raw profile to
// LLVM_PROFILE_FILE (`<run dir>/train-N-%m.profraw`) and loads the instrumented core libraries named by DIGI_SHARC_CORE_LIB_<DEV>.
import { join } from 'node:path';

const FRAMES = /frames_completed: (\d+)/;
const ELAPSED = /coupled_workload_elapsed_seconds=([0-9.]+)/;
const TIMING = /^native_audio_link_timing_window=.*$/m;

/**
 * The gates of the desktop app's `--pgo-train` run: its elapsed time, the frames it completed (a deterministic count) and its timing line.
 * @throws {Error} when a line is missing or the frame count differs
 */
export const appGates = (text, expectedFrames) => {
  const grab = (pattern, what) => {
    const found = pattern.exec(text);
    if (!found) throw new Error(`gate: ${what} not found in the output of the workload`);
    return found;
  };
  const frames = Number(grab(FRAMES, 'frames_completed')[1]);
  if (frames !== expectedFrames) throw new Error(`gate: frames_completed ${frames} != ${expectedFrames}`);
  return { elapsed: Number(grab(ELAPSED, 'elapsed seconds')[1]), frames, line: grab(TIMING, 'timing window')[0] };
};

/** @returns {string | undefined} the name of the first scenario of a `coupled-run` report whose gates failed */
export const failedGate = (report) => report?.scenarios?.find((s) => s.gates?.ok === false)?.name;

export class WorkloadRunner {
  #files;
  #stream;
  #env;

  /**
   * @param {{ files: import('./node-file-system.mjs').NodeFileSystem, stream: (argv: string[], options?: { env?: object, label?: string, echo?: 'stderr' | 'both' }) => Promise<{ status: number | null, stdout: string, stderr: string }>,
   *   env: Record<string, string | undefined> }} options
   */
  constructor({ files, stream, env }) {
    this.#files = files;
    this.#stream = stream;
    this.#env = env;
  }

  /**
   * One pass of the workload.
   * @param {any} plan the training plan
   * @param {{ binary: string, libraries: Record<string, string>, rawDir: string, number: number, outDir: string }} run `libraries`: device -> instrumented library
   * @returns {Promise<{ seconds: number, line?: string }>} wall seconds of the pass, and for the app its timing line
   */
  async run(plan, { binary, libraries, rawDir, number, outDir }) {
    this.#files.makeDir(outDir);
    const extra = {
      LLVM_PROFILE_FILE: join(rawDir, `train-${number}-%m.profraw`),
      ...Object.fromEntries(
        Object.entries(libraries).map(([d, path]) => [`DIGI_SHARC_CORE_LIB_${d.toUpperCase()}`, path]),
      ),
    };
    return plan.kind === 'app'
      ? await this.#app(plan, binary, extra, outDir, number)
      : await this.#coupled(plan, binary, extra, outDir);
  }

  async #app(plan, binary, extra, outDir, number) {
    const env = { ...this.#env, ...plan.env, ...extra, DYLD_LIBRARY_PATH: join(binary, '..') };
    const log = join(outDir, `train-${number}.log`);
    const started = Date.now();
    const done = await this.#stream(['/usr/bin/time', '-lp', binary, '--pgo-train'], {
      env,
      label: 'pgo train',
      echo: 'both',
    });
    const text = `${done.stdout ?? ''}${done.stderr ?? ''}`;
    this.#files.writeText(log, text);
    if (done.status !== 0)
      throw new Error(`workload failed (exit ${done.status}), see ${log}:\n${text.split('\n').slice(-25).join('\n')}`);
    const gates = appGates(text, plan.expectedFrames);
    return { seconds: (Date.now() - started) / 1000, line: gates.line };
  }

  async #coupled(plan, binary, extra, outDir) {
    const started = Date.now();
    for (const item of plan.items) {
      const report = join(outDir, `${item.label}.json`);
      this.#files.remove(report);
      const argv = [
        binary, ...item.inputArgs, '--scenarios', item.scenarios, ...item.names.flatMap((n) => ['--scenario', n]),
        ...(item.seconds === null ? [] : ['--seconds', String(item.seconds)]), '--out', report,
      ]; // prettier-ignore
      const done = await this.#stream(argv, {
        env: { ...this.#env, ...extra, ...item.env },
        label: 'pgo train',
        echo: 'both',
      });
      const result = this.#files.readJson(report);
      if (done.status !== 0 || !result)
        throw new Error(
          `${item.device.toUpperCase()} workload ${item.label} failed (exit ${done.status}):\n${(done.stderr ?? '').slice(-1500)}`,
        );
      const failed = failedGate(result);
      if (failed) throw new Error(`${item.device.toUpperCase()} workload gate failed: ${failed}`);
    }
    return { seconds: (Date.now() - started) / 1000 };
  }
}
