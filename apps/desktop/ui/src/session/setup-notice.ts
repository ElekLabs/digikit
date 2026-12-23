// The notice of a setup that failed after the emulator booted: the emulator runs core-only (the runtime's own safe mode), and one warning says what
// could not be installed and why. It goes when the setup is not failed (a new boot, or the emulator stopped). The owner of this notice and nothing else.
import { createEffect } from 'solid-js';
import type { SetupResult } from '../emulator/run-state';
import type { Notices } from '../notices/notices';

export const SETUP_NOTICE = 'emulator-setup';

export interface SetupNoticeDeps {
  notices: Pick<Notices, 'post' | 'clear'>;
  /** How the setup after the last boot ended (`emulator/run-state.ts`). */
  setup(): SetupResult | undefined;
}

export function createSetupNotice(deps: SetupNoticeDeps) {
  createEffect(() => {
    const setup = deps.setup();
    if (typeof setup !== 'object') return deps.notices.clear(SETUP_NOTICE);
    deps.notices.post({
      key: SETUP_NOTICE,
      tone: 'warn',
      text: `The emulator started without ${setup.what}: ${setup.reason}`,
    });
  });
}
