import { execFile } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { promisify } from 'node:util';
import { repoRoot } from '@digi/test-support';
import { type Session } from '@digi/test-support/device';
import { startNoProgressWatchdog } from '@digi/test-support/emulator/watchdog';
import { timePhase, timingContext } from '../timing.ts';

const exec = promisify(execFile);

export interface TransferEvent {
  event: string;
  loaded?: string[];
  missing?: string[];
}

/** `wb transfer` against this daemon (the workbench's own install engine), preserving stdout/stderr even on failure. There is no wall
 * limit: the command ends with the firmware's answer (`loaded`, or a refusal and a non-zero exit), and the no-progress watchdog on the
 * daemon (the same helper as the rig's) stops it when the emulator stops advancing. A restart that is slow under host load passes. */
export async function transferCommand(
  session: Session,
  args: string[],
  artifactFile: string,
  watch: { stalledPolls?: number; intervalMs?: number; expectLog?: string[] } = {},
): Promise<TransferEvent[]> {
  return timePhase(
    `cli.${args[0] ?? 'command'}`,
    async () => {
      fs.mkdirSync(path.dirname(artifactFile), { recursive: true });
      const command = [
        'tools/devtools/wb.mjs',
        '--emu',
        '--run-dir',
        session.runDir,
        '--library',
        // the prepared modules and services of this checkout (`nx run <id>:pack`), the library the other device tests install from
        process.env.DIGI_RUNTIME_MODULES ?? 'dist/modules',
        ...(watch.expectLog?.length ? ['--expect-log', watch.expectLog.join(',')] : []),
        'transfer',
        ...args,
      ];
      let stdout: string;
      let stderr: string;
      const running = exec('node', command, { cwd: repoRoot(), maxBuffer: 4 * 1024 * 1024 });
      const dog = startNoProgressWatchdog(
        {
          status: () => session.status(),
          watchStatus: () => session.watchStatus(),
          close: async () => {
            (running as { child?: { kill(): void } }).child?.kill();
          },
          runDir: session.runDir,
        },
        watch,
      );
      try {
        const result = await running;
        stdout = result.stdout;
        stderr = result.stderr;
      } catch (error) {
        const output = error as Error & { stdout?: string; stderr?: string };
        const stalled = dog.tripped ? `; the emulator stopped advancing: ${dog.tripped}` : '';
        fs.writeFileSync(artifactFile, `${output.stdout ?? ''}\n${output.stderr ?? ''}\n${output.message}`);
        throw new Error(`wb transfer ${args.join(' ')} failed: ${output.message}${stalled}; see ${artifactFile}`, {
          cause: error,
        });
      } finally {
        dog.stop();
      }
      fs.writeFileSync(artifactFile, `${stdout}\n${stderr}`);
      return stdout
        .split('\n')
        .filter((line) => line.startsWith('{'))
        .map((line) => JSON.parse(line) as TransferEvent);
    },
    timingContext(session),
  );
}

/** `wb transfer install --restart` against the already-running daemon: the modules (and the services they need), the selection, the restart and the wait for their registration. `alongside` modules are installed and selected with it (the debug module, for a test that reads the log). */
export async function cliInstall(
  session: Session,
  moduleId: string,
  artifactDirectory: string,
  alongside: string[] = [],
  watch: { stalledPolls?: number; intervalMs?: number } = {},
): Promise<void> {
  await timePhase(
    'cli.install-restart',
    async () => {
      const events = await transferCommand(
        session,
        ['install', moduleId, ...alongside, '--restart'],
        path.join(artifactDirectory, 'install.log'),
        watch,
      );
      const result = events.find((event) => event.event === 'loaded');
      if (![moduleId, ...alongside].every((id) => result?.loaded?.includes(id))) {
        throw new Error(`install --restart did not load ${moduleId}: ${JSON.stringify(events)}`);
      }
    },
    { ...timingContext(session), detail: moduleId },
  );
}
