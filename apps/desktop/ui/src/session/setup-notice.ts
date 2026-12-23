// The one notice of an emulator that runs core-only (the runtime's own safe mode). It is one notice under one key, owned here and nowhere else:
// when the setup after the boot failed, it says what could not be installed, why, and what to do; when the runtime reports a boot that is not
// normal with no setup failure known (for example an incompatible package already on the card), it shows the runtime's own text. It goes when
// neither holds (a new boot that is normal, or the emulator stopped).
import { createEffect } from 'solid-js';
import type { SetupResult } from '../emulator/run-state';
import type { Notices } from '../notices/notices';

export const SETUP_NOTICE = 'emulator-setup';

export interface SetupNoticeDeps {
  notices: Pick<Notices, 'post' | 'clear'>;
  /** How the setup after the last boot ended (`emulator/run-state.ts`). */
  setup(): SetupResult | undefined;
  /** The runtime's report of a boot that is not normal, as one line; none for a normal boot (`startup/boot-monitor.ts`). */
  runtimeReport(): string | undefined;
}

export function createSetupNotice(deps: SetupNoticeDeps) {
  createEffect(() => {
    const setup = deps.setup();
    const report = deps.runtimeReport();
    const text =
      typeof setup === 'object'
        ? `The emulator started without ${setup.what}: ${setup.reason}${setup.fix ? ` ${setup.fix}` : ''} It runs core only.`
        : report;
    if (text) deps.notices.post({ key: SETUP_NOTICE, tone: 'warn', text });
    else deps.notices.clear(SETUP_NOTICE);
  });
}
