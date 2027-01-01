// RESTART the device, wait for the boot and report what MODULES lists.
import type { DkModule, DkSession } from '@digi/dk-session';
import type { Emit } from './transfer-types.ts';
import { DkError, fmtVersion } from '@digi/dk-session';
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import { requireRuntime } from '../card/apply.ts';

/** What the caller knows about the image it expects after the restart (each part optional). */
export interface ExpectedImage {
  /** The id of the flashed image as 16 hex digits (`DkInfoFull.image_id`). */
  imageId?: string;
  /** The packed runtime version (`DkInfoFull.runtime`). */
  runtime?: number;
}

/**
 * RESTART, wait for the boot (a changed INFO boot report), then report what MODULES lists (the names, and the entries as the device sent them). Which modules were expected, and which of them failed, is the caller's: see `addToBootSelection`.
 * A restart counts only as a new boot: a changed INFO boot report (`requireBootEvidence` against the report read before the RESTART), never the debug log, which the app edition lacks, so a port that stays listed or an old image that answers again proves nothing.
 * INFO after the boot must report the image id and runtime version read before (or those the caller names in `opts.expect`).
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
    expect?: ExpectedImage;
  } = {},
): Promise<{ loaded: string[]; modules: DkModule[] }> {
  const info = await s.info();
  requireRuntime(info);
  // a core-only boot loads no module and its next boot reports the same, so the wait below would see no new boot
  if (info.boot?.reason === BOOT_LEVEL.SAFE_CORE_ONLY)
    throw new Error(
      'The device shows CORE ONLY: its system package does not run, so no module can load. It was not restarted. Install the system package.',
    );
  emit({ event: 'restart' });
  await s.restart();
  emit({ event: 'wait', modules: [] });
  const { bootTimeoutMs, expect, ...rest } = opts;
  const modules = await s.waitForRestart({
    ...rest,
    requireBootEvidence: true,
    bootBefore: info.boot,
    timeoutMs: bootTimeoutMs,
  });
  // A restart keeps the image: unless the caller names another, the image and runtime read before must answer after.
  const want = { imageId: info.image_id ?? undefined, runtime: info.runtime, ...expect };
  checkImage(await s.info(), want);
  const loaded = modules.map((m) => m.name);
  emit({ event: 'done', restarted: true, loaded });
  return { loaded, modules };
}

function checkImage(info: { image_id: string | null; runtime: number }, expect: ExpectedImage): void {
  if (expect.imageId !== undefined && info.image_id !== expect.imageId)
    throw new DkError({
      error: `after the restart the device reports image ${info.image_id ?? 'none'}, expected ${expect.imageId}`,
      kind: 'device',
    });
  if (expect.runtime !== undefined && info.runtime !== expect.runtime)
    throw new DkError({
      error: `after the restart the device reports runtime ${fmtVersion(info.runtime)}, expected ${fmtVersion(expect.runtime)}`,
      kind: 'device',
    });
}
