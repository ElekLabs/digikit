// RESTART the device, wait for the boot and report what MODULES lists.
import type { DkModule, DkSession } from '@digi/dk-session';
import type { Emit } from './transfer-types.ts';
import { requireRuntime } from './card-store.ts';

/**
 * RESTART, wait for the boot (the log: BOOT_START, then FW_READY), then report what MODULES lists (the names, and the entries as the device sent them). Which modules were expected, and which of them failed, is the caller's: see `addToBootSelection`.
 * The waits run on the session's clock (`DkSession.waitForRestart`): no timer of its own.
 */
export async function restartDevice(
  s: DkSession,
  emit: Emit = () => {},
  opts: {
    signal?: AbortSignal;
    stillBooting?: () => boolean | Promise<boolean>;
    bootTimeoutMs?: number;
    loadedTimeoutMs?: number;
  } = {},
): Promise<{ loaded: string[]; modules: DkModule[] }> {
  const info = await s.info();
  requireRuntime(info);
  emit({ event: 'restart' });
  await s.restart();
  emit({ event: 'wait', modules: [] });
  const { bootTimeoutMs, ...rest } = opts;
  const modules = await s.waitForRestart({ ...rest, timeoutMs: bootTimeoutMs });
  const loaded = modules.map((m) => m.name);
  emit({ event: 'done', restarted: true, loaded });
  return { loaded, modules };
}
