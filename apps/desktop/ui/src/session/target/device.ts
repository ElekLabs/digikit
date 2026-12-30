// The device target of a workspace: a MIDI port, and nothing a workspace keeps running. It owns the opening and closing of its session (the app's
// MIDI link) and the identify read of the device on it. A save takes nothing from it (`capture` is none).
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { sameTarget, type Target } from '@digi/workbench-core/transfer/target.ts';
import type { HardwareFacts } from '../../workspace/workspace-decisions';
import type { TargetFacts, WorkspaceTarget } from './target';

export interface DeviceTargetDeps {
  document: { current(): WorkspaceDocument | undefined };
  appTarget(): Target;
  /** The app's target switch: it opens the MIDI port of a `midi` target. */
  select(target: Target): Promise<void>;
  /** Give up on every request of the selected target's session that waits for the device (the Cancel button): each fails `cancelled`. */
  cancelPending(): void;
  /** The device on the selected target: its model, OS, runtime and image id, as the protocol's own reply deadlines allow. Rejects when none answers. */
  read(): Promise<HardwareFacts>;
}

/** The planner's facts of the device target: the document has a device on a port, and the app's target is a MIDI port. It keeps nothing running. */
export const deviceFacts = (doc: WorkspaceDocument | undefined, appTarget: Target): TargetFacts => ({
  declared: doc?.target === 'hardware' && !!doc.hardware,
  selected: appTarget.kind === 'midi',
  active: false,
  booting: false,
});

export interface DeviceTarget extends WorkspaceTarget {
  /**
   * The device on `port` (the selected one without a port): its port is selected first, and an abort of `signal` gives up the read. Rejects when
   * no device answers or the read is stopped.
   */
  identify(port: string | undefined, signal: AbortSignal): Promise<HardwareFacts>;
}

export function createDeviceTarget(options: DeviceTargetDeps): DeviceTarget {
  const target: DeviceTarget = {
    kind: 'device',
    owns: (candidate) => candidate.kind === 'midi',
    facts: () => deviceFacts(options.document.current(), options.appTarget()),
    capture: () => ({ capture: 'none' }),
    attach: (selected) => options.select(selected),
    async identify(port, signal) {
      if (signal.aborted) throw new Error('The read was stopped.');
      if (port && !sameTarget(options.appTarget(), { kind: 'midi', port })) await target.attach({ kind: 'midi', port });
      const stop = () => options.cancelPending();
      signal.addEventListener('abort', stop, { once: true });
      try {
        return await options.read();
      } finally {
        signal.removeEventListener('abort', stop);
      }
    },
  };
  return target;
}
