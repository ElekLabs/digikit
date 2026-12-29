import { execFile, spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { promisify } from 'node:util';
import { supervisor } from '@digi/control-client';
import { repoRoot } from '../firmware-inputs.ts';
import { KEPT_TEST_ENV, keptTestDirs, keptTestLockDir } from './kept-test.ts';
import { lockRunDir, quitDaemon, answers } from './kept.ts';
import { watchKeptTestLog } from './test-log.ts';

const run = promisify(execFile);

/** The part of an Nx target `dk:dev --test` reads. */
export interface NxTarget {
  options?: { command?: string; env?: Record<string, string> };
}

/** The half of a device test file that runs one device: the Nx target to build for, the vitest script and the environment the gate gives it. */
export interface TestHalf {
  target: string;
  script: string;
  env: Record<string, string>;
}

/** The Nx target of FILE (a path below the repository root) for DEVICE among the TARGETS of its project, read from the command each target runs. */
export function halfOf(targets: Readonly<Record<string, NxTarget>>, file: string, device: string): TestHalf {
  const suffix = path.basename(file).replace(/\.device\.test\.ts$/, '');
  const names = [`test-device--${suffix}--${device}`, `test-device--${device}`];
  for (const name of names) {
    const options = targets[name]?.options;
    const command = options?.command ?? '';
    // the tests of the file are named by their path from tests/regression, `../../<file>`
    if (!command.includes(`../../${file}`)) continue;
    const script = /@digi\/regression (test:\w+)/.exec(command)?.[1];
    if (!script) break;
    const { DIGI_COVERAGE_OUT: _coverage, ...env } = options?.env ?? {};
    return { target: name, script, env };
  }
  throw new Error(
    `${file} has no ${device} half of a regression device test (looked for ${names.join(' and ')}); only a ${'`'}*.device.test.ts${'`'} file of a project that has the device runs under dk:dev --test`,
  );
}

/** What `dk:dev --test` does to the world; the tests give fakes. */
export interface TestRunIo {
  /** The Nx project of FILE (the nearest project.json above it). */
  projectOf(file: string): string | undefined;
  /** The targets of PROJECT. */
  targets(project: string): Promise<Record<string, NxTarget>>;
  /** Build everything the half depends on (its dependencies run, its own command does not). Resolves with the exit code. */
  build(project: string, target: string): Promise<number>;
  /** Run the vitest script of tests/regression on FILE; resolves with the exit code. */
  vitest(script: string, file: string, env: Record<string, string>): Promise<number>;
  lock(device: string, onWait: () => void): Promise<() => void>;
  /** Take the position of the log of the kept test daemon of DEVICE (when one answers) before the run; `finish` reads what the run caused. Never fails the run. */
  watchLog(device: string, expect: ReadonlySet<string>): Promise<LogWatch>;
  /** End the kept test daemons of DEVICE; the run directories stopped. */
  stop(device: string): Promise<string[]>;
  log(line: string): void;
}

/** The log of a `--test` run: the lines of the log check (the same as a `dk:dev` call prints) and the file with the events. */
export interface LogWatch {
  finish(): Promise<{ lines: string[]; file?: string }>;
}

export interface TestRequest {
  file: string;
  device: string;
  stop: boolean;
  /** `--expect-log`: log kinds whose errors are expected (they are marked in the lines; the exit code is the test's own). */
  expect: ReadonlySet<string>;
}

/** `dk:dev --test FILE`: build what the file's half depends on (cached tasks), then run its vitest against the kept daemon of the device. Returns the exit code. */
export async function runTest(request: TestRequest, io: TestRunIo): Promise<number> {
  if (request.stop) {
    const stopped = await io.stop(request.device);
    for (const dir of stopped) io.log(`${request.device}: kept test daemon stopped (${path.basename(dir)})`);
    if (!stopped.length) io.log(`${request.device}: no kept test daemon`);
    return 0;
  }
  const project = io.projectOf(request.file);
  if (!project) throw new Error(`${request.file}: no Nx project above it`);
  const half = halfOf(await io.targets(project), request.file, request.device);
  io.log(`dk:dev --test: ${project}:${half.target}`);
  const built = await io.build(project, half.target);
  if (built !== 0)
    throw new Error(`the dependencies of ${project}:${half.target} failed to build (nx exited ${built})`);
  const unlock = await io.lock(request.device, () =>
    io.log(`Waiting for another dk:dev --test on ${request.device}...`),
  );
  try {
    const watch = await io.watchLog(request.device, request.expect);
    const code = await io.vitest(half.script, request.file, { ...half.env, [KEPT_TEST_ENV]: '1' });
    // the lines of the log check end the run; the test's own result is the exit code, whatever the log says
    const log = await watch.finish();
    for (const line of log.lines) io.log(line);
    if (log.file) io.log(`log ${log.file}`);
    return code;
  } finally {
    unlock();
  }
}

/** The nearest project.json at or above FILE, as its project name. */
function projectName(root: string, file: string): string | undefined {
  for (let dir = path.dirname(path.join(root, file)); dir.startsWith(root) && dir !== root; dir = path.dirname(dir)) {
    const config = path.join(dir, 'project.json');
    if (fs.existsSync(config)) return (JSON.parse(fs.readFileSync(config, 'utf8')) as { name?: string }).name;
  }
  return undefined;
}

/** The real effects: Nx and pnpm as children with the terminal, the lock and the daemons of the dev loop. */
export function realTestRunIo(root: string = repoRoot()): TestRunIo {
  const child = async (command: string, args: string[], env: Record<string, string> = {}): Promise<number> => {
    const proc = spawn(command, args, { cwd: root, stdio: 'inherit', env: { ...process.env, ...env } });
    return (await supervisor.exited(proc)).code ?? 1;
  };
  return {
    projectOf: (file) => projectName(root, file),
    async targets(project) {
      const { stdout } = await run('node', ['tools/nx/nx.mjs', 'show', 'project', project, '--json'], {
        cwd: root,
        maxBuffer: 64 << 20,
      });
      return (JSON.parse(stdout) as { targets: Record<string, NxTarget> }).targets;
    },
    // `--command=true` replaces the command of the target: Nx runs every task it depends on, then this one runs nothing
    build: (project, target) => child('node', ['tools/nx/nx.mjs', 'run', `${project}:${target}`, '--command=true']),
    vitest: (script, file, env) => child('pnpm', ['--filter', '@digi/regression', script, `../../${file}`], env),
    lock: (device, onWait) => lockRunDir(keptTestLockDir(device), onWait),
    watchLog: watchKeptTestLog,
    async stop(device) {
      const stopped: string[] = [];
      for (const dir of keptTestDirs(device)) {
        if (!(await answers(dir))) continue;
        await quitDaemon(dir);
        stopped.push(dir);
      }
      return stopped;
    },
    log: (line) => console.error(line),
  };
}
