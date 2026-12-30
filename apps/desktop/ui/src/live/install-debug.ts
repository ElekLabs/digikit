// Put the debug module on the target and start it again: the action of every view that needs it.
import type { TransferApp } from '@digi/workbench-core/transfer/app.ts';
import { requireInstalled } from '@digi/workbench-core/transfer/transfer-core.ts';

const DEBUG_MODULE = 'digikit/debug';

/** `check` throws when the target is no longer the one asked for; `current` is false when the view that asked is gone. */
export function installDebugModule(app: TransferApp, check: () => void, current: () => boolean = () => true) {
  return app.jobs.runJob('Install debug module', { group: 'target' }, async () => {
    check();
    requireInstalled(await app.backend.install([DEBUG_MODULE], () => {}));
    if (!current()) return;
    check();
    await app.backend.restart(() => {});
  });
}
