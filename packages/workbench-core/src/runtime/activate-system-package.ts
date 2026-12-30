import {
  DkError,
  hasCap,
  LegacyModulesReplyError,
  poll,
  PollTimeout,
  type DkBootReport,
  type DkInfoFull,
  type DkSession,
} from '@digi/dk-session';
import { systemPackageReads, systemPackageStore } from './system-package.ts';

export type SystemPackageAction = 'put' | 'verify' | 'retry' | 'restart' | 'wait_for_boot' | 'confirm_support';

export interface SystemPackagePlanInput {
  repair: boolean;
  moduleSupport: boolean;
  verifiedPackageOnCard: boolean;
  /** INFO's short device name and the flashed core's version: whether the package runs on that core is part of the plan. */
  device: string;
  core: number;
  /** What the flashed core is and what it was built from, as its identity record says them; empty for a core without one. */
  name: string;
  built: string;
  /** The package's flash facts from its envelope; empty when it has none. */
  facts: string;
}

export interface SystemPackage {
  runtime: number;
  bytes: Uint8Array;
  /** The package's flash facts; none: a flash is needed. */
  facts?: string;
  plan(input: SystemPackagePlanInput): Promise<readonly SystemPackageAction[]>;
}

/** A boot wait gives up after this long with no sign of progress; while `stillBooting` holds, the budget starts again. */
const STALL_MS = 90_000;

type Identity = { device: string; imageId?: string | null };

/** Write and verify the build matching this target, then confirm the new boot answers package commands. */
export async function activateSystemPackage(
  session: Pick<
    DkSession,
    'clock' | 'probe' | 'info' | 'modules' | 'list' | 'verify' | 'put' | 'retry' | 'restart' | 'waitForBoot'
  >,
  pkg: SystemPackage,
  options: {
    identity?: Identity;
    repair?: boolean;
    check: () => void;
    signal?: AbortSignal;
    /**
     * A restart is due and nothing has been written yet: what has to be on the card before it. It runs before the package is written, so a run that
     * stops during it finds the package still out of date and does it all again.
     */
    beforeWrite?: () => Promise<void>;
    /** Capture independent restart evidence before sending the guest RESTART command. */
    beforeRestart?: () => Promise<() => Promise<void>>;
    progress?: (fraction: number | undefined, detail: string) => void;
    /** Each call is a look: true while the target is visibly booting and moving (see `bootProgress`). A wait then gives up only after `STALL_MS` without it. */
    stillBooting?: () => Promise<boolean>;
  },
): Promise<boolean> {
  const { repair, check, signal, progress } = options;
  const checkTarget = () => {
    signal?.throwIfAborted();
    check();
  };
  const quick = signal ? { signal } : true;
  const stillBooting = options.stillBooting;
  const pollBoot = async <T>(
    read: () => Promise<T>,
    done: (value: T) => boolean,
    message: string,
    { retryLegacyModules = false } = {},
  ): Promise<T> => {
    for (;;) {
      await stillBooting?.(); // the look the next one compares with
      try {
        return await pollOnce(read, done, message, retryLegacyModules);
      } catch (error) {
        // a slow boot that still advances is not a stall: wait on, with a fresh budget
        if (error instanceof PollTimeout && (await stillBooting?.())) {
          checkTarget();
          continue;
        }
        throw error;
      }
    }
  };
  const pollOnce = <T>(
    read: () => Promise<T>,
    done: (value: T) => boolean,
    message: string,
    retryLegacyModules: boolean,
  ) =>
    poll(session.clock, read, done, {
      withinMs: STALL_MS,
      intervalMs: session.clock.pollMs ?? 400,
      message,
      retry: (error) => {
        checkTarget();
        // Native MIDI IPC can reject with a string while the selected port reopens.
        return (
          typeof error === 'string' ||
          (retryLegacyModules && error instanceof LegacyModulesReplyError) ||
          // a boot that loads its modules keeps the store busy for longer than the session asks again
          (error instanceof DkError &&
            (error.kind === 'timeout' || error.kind === 'transport' || error.status === 'E_BUSY'))
        );
      },
    });
  const info = async () => {
    checkTarget();
    const current = await session.probe((q) => session.info(q), quick);
    checkTarget();
    return current;
  };
  const initial = await pollBoot(info, () => true, 'System package target');
  const identity = options.identity ?? { device: initial.port, imageId: initial.image_id };
  const confirm = (current: DkInfoFull) => {
    if (current.port !== identity.device || (identity.imageId !== undefined && current.image_id !== identity.imageId))
      throw new Error('The target firmware changed.');
    if (current.runtime !== initial.runtime) throw new Error('The target firmware changed.');
    if (!hasCap(current, 'MODULES')) throw new Error('This runtime does not support system package activation.');
  };
  confirm(initial);
  const moduleSupport = async (current: DkInfoFull, options?: { requireCurrentLayout: boolean }) => {
    const reads = systemPackageReads(current, options);
    await reads.command('MODULES', () => session.probe((q) => session.modules(q), quick));
    checkTarget();
    return !reads.coreOnly;
  };
  const ready = await moduleSupport(initial);
  const plan = async (verifiedPackageOnCard: boolean) => {
    checkTarget();
    const actions = await pkg.plan({
      repair: repair ?? false,
      moduleSupport: ready,
      verifiedPackageOnCard,
      device: initial.port,
      core: initial.runtime,
      name: initial.core_name ?? '',
      built: initial.core_built ?? '',
      facts: pkg.facts ?? '',
    });
    checkTarget();
    return actions;
  };
  // The planner can refuse repair on a healthy target without consulting its card.
  if (repair && ready) await plan(false);

  progress?.(undefined, 'Checking system package');
  const store = systemPackageStore(session, pkg.bytes, { info: initial, check: checkTarget });
  const actions = await plan(await store.verifiedOnCard());
  if (options.beforeWrite && actions.includes('restart')) {
    checkTarget();
    await options.beforeWrite();
  }
  let waitForRestart: (() => Promise<void>) | undefined;
  // The boot report before the restart: without the debug module, the new boot shows as a change from it.
  let bootBefore: DkBootReport | undefined;
  for (const action of actions) {
    checkTarget();
    if (action === 'put' || action === 'retry' || action === 'restart') {
      const current = await info();
      confirm(current);
      if (action === 'restart') bootBefore = current.boot;
      if (current.card_read_only) throw new Error('The device card store is read-only.');
      if (current.upload_open) throw new Error('Another upload is in progress on this target.');
      checkTarget();
    }
    switch (action) {
      case 'put':
        progress?.(0, 'Uploading system package');
        await store.put((sent, total) => {
          checkTarget();
          progress?.(sent / total, 'Uploading system package');
        });
        break;
      case 'verify':
        progress?.(undefined, 'Verifying system package');
        await store.verify();
        break;
      case 'retry':
        await session.retry();
        break;
      case 'restart':
        progress?.(undefined, 'Restarting for system package');
        if (options.beforeRestart) {
          waitForRestart = await options.beforeRestart();
          checkTarget();
        }
        await session.restart();
        break;
      case 'wait_for_boot':
        try {
          if (waitForRestart) await waitForRestart();
          else await session.waitForBoot(STALL_MS, { signal, requireBootEvidence: true, bootBefore, stillBooting });
        } catch (error) {
          if (!(error instanceof DkError && error.kind === 'timeout')) throw error;
          throw new Error(
            `Could not confirm system package activation (${error.message}). Restart the device manually and check module support in Transfer.`,
            { cause: error },
          );
        }
        break;
      case 'confirm_support':
        progress?.(undefined, 'Confirming module support');
        try {
          await pollBoot(
            async () => {
              const current = await info();
              confirm(current);
              return moduleSupport(current, { requireCurrentLayout: true });
            },
            (active) => active,
            'Module support after system package restart',
            // RESTART can acknowledge before the old package stops answering.
            { retryLegacyModules: true },
          );
        } catch (error) {
          // with a progress look the budget ran out because the CPU stopped, not because the boot is slow
          if (stillBooting && error instanceof PollTimeout)
            throw new Error('The emulator stopped while confirming module support. Reload to try again.', {
              cause: error,
            });
          throw error;
        }
        break;
    }
  }
  checkTarget();
  return actions.length > 0;
}
