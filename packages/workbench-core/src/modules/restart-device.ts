// RESTART the device, wait for the boot and report what MODULES lists.
import { DkSession } from '@digi/dk-session';
import type { Emit } from './transfer-types.ts';
import { requireRuntime } from './card-store.ts';

/**
 * RESTART, wait for the boot (the log: BOOT_START, then FW_READY), then report what MODULES lists. The page expects no module: it only reports what loaded.
 * The waits run on the session's clock (`DkSession.waitForRestart`): no timer of its own.
 */
export async function restartDevice(
  s: DkSession,
  emit: Emit = () => {},
  opts: {
    signal?: AbortSignal;
    stillBooting?: () => boolean;
    bootTimeoutMs?: number;
    loadedTimeoutMs?: number;
  } = {},
): Promise<{ loaded: string[]; missing: string[] }> {
  const info = await s.info();
  requireRuntime(info);
  emit({ event: 'restart' });
  await s.restart();
  emit({ event: 'wait', modules: [] });
  const { bootTimeoutMs, ...rest } = opts;
  const loaded = (await s.waitForRestart({ ...rest, timeoutMs: bootTimeoutMs })).map((m) => m.name);
  emit({ event: 'done', restarted: true, loaded, missing: [] });
  return { loaded, missing: [] };
}
