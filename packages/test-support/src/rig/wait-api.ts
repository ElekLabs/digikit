import { RuntimeEvents, traceBind, type WaitRecord } from '@digi/dk-session';
import { expect } from 'vitest';
import { emulatorClock } from '../emulated-clock.ts';
import { deviceKeys } from '../keys.ts';
import { MS } from '../session-policy.ts';
import { readViewStack, viewClassOf, viewStackFacts, type StackView } from '../boot-window.ts';
import { emulatorRead } from '../device/boot-window-emulator.ts';
import { Input } from '@digi/target';
import { Ui } from './ui.ts';
import { RuntimeViews } from './runtime-views.ts';
import type { PatchedSession, TestRuntime } from '../device/test-runtime.ts';
import { recordPhase } from '../emulator/timing.ts';

/** A wait turned into a timing record. */
const recordWait = (r: WaitRecord): void => {
  recordPhase(`wait.${r.kind}`, r.wallMs, { what: r.what, clockMs: r.clockMs, ok: r.ok });
};

/** A patched session with the clock, `listen` and `ui` added (also for one built by hand). `readStack`: the view stack reader of a host test whose fake daemon has no guest memory for it (by default the firmware's stack is read from guest memory). */
export function withWaitApi(
  ps: PatchedSession,
  readStack?: () => Promise<StackView[]>,
  /** `observer`: the rig of a free-running runtime, whose protocol calls are not refused: a named view then ends on the VIEW_CHANGED of digikit/debug when the card has it. A card rig pauses the daemon and takes every protocol call through its own `usb`, so its `Ui` reads the stack from guest memory. */
  { observer: observed = false }: { observer?: boolean } = {},
): TestRuntime {
  const { session, dk } = ps;
  const clock = emulatorClock(session);
  let current: RuntimeEvents | undefined;
  // Built on first use: a host test of a helper (a fake session) never reads the view stack, and the device data it needs exists only for a device.
  let facts: ReturnType<typeof viewStackFacts> | undefined;
  const views = async () => {
    facts ??= viewStackFacts(session.options.device);
    if (!facts) throw new Error(`no view stack facts for ${session.options.device}`);
    return readViewStack(emulatorRead(session), facts);
  };
  traceBind({
    now: () => clock.now(),
    test: () => expect.getState().currentTestName,
    file: () => expect.getState().testPath,
  });
  let observer: RuntimeViews | undefined;
  const listen = async (opts?: { fromBoot?: boolean }) => {
    const events = new RuntimeEvents(dk, clock, { onWait: recordWait });
    await events.listen(opts);
    current = events;
    return events;
  };
  observer = new RuntimeViews(dk, session.options.device, async () => current ?? (await listen()));
  return {
    ...ps,
    clock,
    listen,
    ui: new Ui(
      Input.panel(session.client, clock, deviceKeys(session.options.device), { instrPerMs: MS }),
      clock,
      () => current,
      recordWait,
      session,
      readStack ?? views,
      (name) => viewClassOf(session.options.device, name),
      observed ? observer : undefined,
    ),
  };
}
