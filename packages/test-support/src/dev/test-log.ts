import path from 'node:path';
import { LogCheck, failed, reportLines } from '@digi/dk-session';
import { fileLogMemory, saveFullLog } from '@digi/workbench-core/node/log-check-files.ts';
import type { Device } from '../firmware-inputs.ts';
import type { DspMode } from '../session-policy.ts';
import { attachDevEmu } from './io.ts';
import { answers } from './kept.ts';
import { keptTestDirs } from './kept-test.ts';
import { defaultShotRoot } from './request.ts';
import type { LogWatch } from './test-run.ts';

/** The DSP mode in the name of a kept test daemon's directory (`run-test-<device>-<dsp>[-b<key>]`). */
const modeOf = (dir: string, device: string): DspMode =>
  path.basename(dir).slice(`run-test-${device}-`.length).split('-')[0] as DspMode;

/**
 * The log of `dk:dev --test`: the position of each kept test daemon of DEVICE that answers now, and at the end what the run caused. A daemon the run started has no
 * position: its log is read from the start of its boot. Every failure here is a line, never a failure of the run.
 */
export async function watchKeptTestLog(device: string, expect: ReadonlySet<string>): Promise<LogWatch> {
  const open = async (dir: string, fromBoot: boolean) => {
    const emu = await attachDevEmu(dir, device as Device, modeOf(dir, device));
    const check = new LogCheck({
      source: emu.log,
      memory: fileLogMemory(path.join(dir, 'log-position.json')),
      clock: emu.clock,
      expect,
    });
    await check.begin({ fromBoot });
    return { emu, check };
  };
  const running = new Map<string, Awaited<ReturnType<typeof open>>>();
  const attempt = async (what: string, run: () => Promise<void>): Promise<string | undefined> => {
    try {
      await run();
    } catch (error) {
      return `log: ${what}: ${error instanceof Error ? error.message : String(error)}`;
    }
  };
  let start: string | undefined;
  for (const dir of keptTestDirs(device))
    if (await answers(dir))
      start ??= await attempt(
        'could not take the position of the log',
        async () => void running.set(dir, await open(dir, false)),
      );
  return {
    async finish() {
      const lines: string[] = [];
      if (start) lines.push(start);
      let file: string | undefined;
      for (const dir of keptTestDirs(device)) {
        if (!(await answers(dir))) continue;
        const note = await attempt('could not read the log', async () => {
          const kept = running.get(dir) ?? (await open(dir, true));
          running.delete(dir);
          const report = await kept.check.end();
          await kept.emu.detach();
          lines.push(...reportLines(report));
          if (failed(report))
            lines.push(`the log has ${report.failing.length} error(s); the test's own result is the exit code`);
          file ??= saveFullLog(report, path.join(defaultShotRoot(), device, 'test-log.txt'));
        });
        if (note) lines.push(note);
      }
      for (const kept of running.values()) await kept.emu.detach().catch(() => undefined);
      return { lines, ...(file ? { file } : {}) };
    },
  };
}
