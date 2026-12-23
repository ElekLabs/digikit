import { expect, test } from 'vitest';
import { emulatorClock, waitClock } from '@digi/test-support';
import { bootInfo, bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { drainInputs } from '@digi/regression/runtime/fx-session.ts';
import { introNow, safeFrame } from '@digi/regression/runtime/intro-frame.ts';
import { stateName } from '@digi/regression/runtime/load-states.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  dsp: 'sharc',
  modules: ['test/c-demo', 'test/entry-demo', 'test/dyn-crash'],
  plusdrive: true,
});

/**
 * Safe mode by the REC key (the rest of safe-mode.device.test.ts runs on link). The key is pressed before the cold boot through the daemon's
 * `initial_buttons`, which the daemon accepts only with the coupled engine (`firmware_load/inner.rs`: "requires configured coupled audio"):
 * these rigs keep the SHARC for that reason, not for a DSP read.
 */
const E_SAFE_MODE = -44;
const SAFE_KEY = 2;

// REC (the safe-mode key) is queued before the cold boot: held, or pressed and released.
for (const held of [true, false]) {
  cardRigs(
    `cold boot with REC ${held ? 'held' : 'released'}`,
    { dsp: 'sharc',
      roots: RT, // default tier: these two cases run in the normal gate
      symbols: CARD_SYMBOLS,
      startEmpty: true,
      initial: ({ mod }) => ({ modules: ['test/c-demo'], selection: [mod('test/c-demo').name] }),
      initialButtons: held
        ? [{ key: 'RECORD', down: true }]
        : [
            { key: 'RECORD', down: true },
            { key: 'RECORD', down: false },
          ],
    },
    (h) => {
      test(
        held ? 'REC held: safe mode (key), no module loaded' : 'REC released: no safe mode, the module loads',
        async () => {
          await expectPollEmulated(h.session, async () => (await bootInfo(h.session, h.plan)).uiReached, (value) => expect(value).toBe(1), { emulatedMs: 30000 });
          // Check the first decision, not a later boot: a wrong safe result must fail here.
          const first = await bootInfo(h.session, h.plan);
          expect(first).toMatchObject({ safe: held ? 1 : 0, reason: held ? SAFE_KEY : 0, count: 1 });
          // the safe-mode screen replaces the stock intro in a safe boot only (its bytes are the host test's fixture)
          const shown = await introNow(h.session);
          expect(shown.equals(safeFrame('key')), held ? 'REC held: the SAFE MODE / REC HELD frame' : 'REC released: not the safe-mode frame').toBe(held);
          expect(shown.equals(safeFrame('counter')), 'never the counter frame').toBe(false);
          const info = held ? first : await bootInfoLoaded(h.session, h.plan);
          expect(info).toMatchObject({ loaded: held ? 0 : 1 });
          if (held) {
            // a safe boot skips every selected module and reports it (the checks of the deleted counter-2 test of a module that resets in its init)
            expect(info.allResults[0], 'safe mode reports the module').toBe(E_SAFE_MODE);
            expect(stateName(info.states[0]!), 'and skips it').toBe('SKIPPED');
          }
          await rpc(h.session, 'run.mode', { mode: 'free' });
          try {
            if (held) await rpc(h.session, 'input.button', { code: h.session.key('RECORD'), down: false });
            await waitClock(emulatorClock(h.session), 100); // 150 frames of the released key reach the firmware
          } finally {
            try {
              await drainInputs(h.session);
            } finally {
              await rpc(h.session, 'run.mode', { mode: 'paused' });
            }
          }
        },
      );
    },
  );
}

