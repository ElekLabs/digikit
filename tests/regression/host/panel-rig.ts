import { button, encoder, type StackView } from '@digi/test-support';
import { Session } from '@digi/test-support/device';
import { FakeDaemon } from '@digi/test-support/fakes/fake-daemon';
import { emulatorDk } from '@digi/test-support/rig/waits';
import { withWaitApi } from '../wait-api.ts';

/**
 * A session over a fake daemon for the contracts of the panel helpers (`tests/regression/runtime/*-ui.ts`, `panel-ops.ts`, `project-menus.ts`): the real `Session`, `Ui` and
 * `rt.ui` waits, and the daemon records every panel input. `stack: 'moving'` gives the firmware's view stack a new top view on every tap, so a wait for a view change ends at once.
 */
export async function panelRig({ stack, options = {} }: { stack?: 'moving'; options?: { stallMs?: number } } = {}) {
  const daemon = await FakeDaemon.start();
  const session = await Session.attach({ device: 'dn2', firmware: 'fake', ...options }, daemon.runDir);
  const views = stack
    ? async (): Promise<StackView[]> => [{ view: daemon.of('input.tap').length, vptr: 0, opaque: 0 }]
    : undefined;
  const rt = withWaitApi({ session, dk: emulatorDk(session), close: () => session.close() }, views);
  const code = (name: string) => button(name, 'dn2');
  return {
    daemon,
    session,
    rt,
    /** The wire codes of the named keys, to compare with `taps()`. */
    keys: (...names: string[]) => names.map(code),
    /** The keys tapped so far, in order (wire codes). */
    taps: () => daemon.of('input.tap').map((c) => c.params.code as number),
    /** Every key event in order: `tap:CODE`, `down:CODE`, `up:CODE`. */
    presses: () =>
      daemon.calls
        .filter((c) => c.method === 'input.tap' || c.method === 'input.button')
        .map((c) =>
          c.method === 'input.tap' ? `tap:${c.params.code}` : `${c.params.down ? 'down' : 'up'}:${c.params.code}`,
        ),
    code,
    turns: () =>
      daemon
        .of('input.turn')
        .map((c) => ({ encoder: c.params.encoder as number, detents: c.params.detents as number })),
    encoder,
    async close() {
      await session.detach();
      await daemon.close();
    },
  };
}
