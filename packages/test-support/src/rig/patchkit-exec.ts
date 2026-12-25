import { execFile } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { promisify } from 'node:util';
import { repoRoot } from '../firmware-inputs.ts';

const exec = promisify(execFile);
const root = repoRoot();

/** The patchkit binary: `DIGI_PATCHKIT` (the gate sets it), else dist/patchkit/patchkit (nx run patchkit:cli). */
export function patchkitBinary(): string {
  const given = process.env.DIGI_PATCHKIT;
  if (given) {
    if (!fs.existsSync(given)) throw new Error(`DIGI_PATCHKIT names a missing file: ${given}`);
    return given;
  }
  const binary = path.join(root, 'dist/patchkit/patchkit');
  if (!fs.existsSync(binary)) throw new Error(`missing ${binary}: run nx run patchkit:cli`);
  return binary;
}

/**
 * `timeout` is a hang guard only and defaults to none: patchkit is a host build step, not a wait on firmware, so its duration depends on machine load and a
 * wall limit tripped (killed at about 31 s) on a busy host. A real hang is caught by the task's own limit.
 */
type Options = { input?: string | Uint8Array; timeout?: number };

/** How a failed or killed command reads in the test report: what ran, how long, how it ended, and the end of stderr. */
export function describeToolFailure(
  command: string,
  args: readonly string[],
  elapsedMs: number,
  error: {
    code?: unknown;
    signal?: string | null;
    killed?: boolean;
    stderr?: unknown;
    stdout?: unknown;
    message?: string;
  },
  timeout?: number,
): string {
  const seconds = (elapsedMs / 1000).toFixed(1);
  const how =
    error.killed && timeout !== undefined
      ? `timed out after ${timeout / 1000} s (ran ${seconds} s, ${error.signal ?? 'killed'})`
      : error.signal
        ? `killed by ${error.signal} after ${seconds} s`
        : `exited ${String(error.code)} after ${seconds} s`;
  const tail = [error.stderr, error.stdout, error.message]
    .map((t) => (typeof t === 'string' ? t : Buffer.isBuffer(t) ? t.toString() : ''))
    .find((t) => t !== '')
    ?.trim()
    .slice(-800);
  return `${path.basename(command)} ${args.join(' ')}: ${how}${tail ? `: ${tail}` : ''}`;
}

/** The patchkit-tools binary: `DIGI_PATCHKIT_TOOLS` (the gate sets it), else dist/patchkit-tools/patchkit-tools (nx run patchkit-tools:cli). */
export function patchkitToolsBinary(): string {
  const given = process.env.DIGI_PATCHKIT_TOOLS;
  if (given) {
    if (!fs.existsSync(given)) throw new Error(`DIGI_PATCHKIT_TOOLS names a missing file: ${given}`);
    return given;
  }
  const binary = path.join(root, 'dist/patchkit-tools/patchkit-tools');
  if (!fs.existsSync(binary)) throw new Error(`missing ${binary}: run nx run patchkit-tools:cli`);
  return binary;
}

async function run(binary: string, args: string[], { input, timeout }: Options) {
  const full = ['--root', process.env.DIGI_PK_ROOT || root, ...args];
  const started = Date.now();
  const child = exec(binary, full, { cwd: root, timeout, maxBuffer: 64 << 20, encoding: 'utf8' });
  if (input !== undefined) child.child.stdin?.end(input);
  try {
    return await child;
  } catch (error) {
    throw new Error(describeToolFailure(binary, args, Date.now() - started, error as never, timeout), { cause: error });
  }
}

/** An Nx task: tools/nx/device-tests.mjs sets DIGI_PATCHKIT_LIVE to '1' or '' for every device task, so a value exported in a shell never leaks in. */
const underNx = () =>
  process.env.DIGI_PATCHKIT_LIVE !== undefined || Object.keys(process.env).some((name) => name.startsWith('NX_TASK_'));

/**
 * The one place that spawns patchkit for a test (tools/nx/check-patchkit-spawn.mjs checks it). Under Nx it throws unless the task is
 * marked live: tools/nx/device-tests.mjs sets DIGI_PATCHKIT_LIVE=1 for a task whose key follows patchkit: a full key (the binary)
 * or an import closure that holds runtime/patchkit.ts (the patchkit key of its device). A test with a merge or narrow key that is not live must not run patchkit: its key
 * would not change with the binary. `DIGI_PK_ROOT` names a module variant. `input` goes to stdin.
 */
export function patchkit(args: string[], options: Options = {}): Promise<{ stdout: string; stderr: string }> {
  if (underNx() && process.env.DIGI_PATCHKIT_LIVE !== '1')
    throw new Error(
      `patchkit ${args[0]}: this task's cache key does not follow patchkit. Import runtime/patchkit.ts in the test (that marks it live), or read the result from dist/bytes (images-<device>.sha256, daemon-test-<device>.key, pack-verdicts.json; live halves key on patchkit-test-<device>.key).`,
    );
  return run(patchkitBinary(), args, options);
}

/**
 * `patchkit-tools` for a test: the host commands that only read (`store dump`). Under Nx it throws unless the task is marked live for the tools:
 * tools/nx/device-tests.mjs sets DIGI_PATCHKIT_TOOLS_LIVE=1 for a task whose import closure holds runtime/patchkit-tools.ts, and that task's key holds the tools binary.
 */
export function patchkitTools(args: string[], options: Options = {}): Promise<{ stdout: string; stderr: string }> {
  if (underNx() && process.env.DIGI_PATCHKIT_TOOLS_LIVE !== '1')
    throw new Error(
      `patchkit-tools ${args[0]}: this task's cache key does not follow patchkit-tools. Import runtime/patchkit-tools.ts in the test (that marks it live).`,
    );
  return run(patchkitToolsBinary(), args, options);
}

/** `patchkit apply --set` for runtime-plan.ts only: its image, plan and address map are hashed in dist/bytes/images-<device>.sha256, so no flag is needed. */
export function patchkitCovered(args: string[], options: Options = {}): Promise<{ stdout: string; stderr: string }> {
  if (args[0] !== 'apply' || !args.includes('--set')) throw new Error('patchkitCovered runs only `apply --set`');
  return run(patchkitBinary(), args, options);
}
