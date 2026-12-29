import { be32, poolOf } from '@digi/dk-session';
import { type Device } from '@digi/test-support';
import { expect, test } from 'vitest';
import { bootInfo, bootInfoLoaded, CMD as MAILBOX, postRaw } from '@digi/regression/runtime/guest-mailbox.ts';
import { currentRecord } from '@digi/regression/runtime/card-record.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { settleHang } from '@digi/regression/runtime/debug-kit.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { introNow, safeFrame } from '@digi/regression/runtime/intro-frame.ts';
import { stateName } from '@digi/regression/runtime/load-states.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';

/**
 * Safe mode and power cuts (the Python scenarios, deleted: safe-fault, safe-late-fault and cut-selection). The reset in
 * a module's init runs in every tier (basic device check); the other cases are full tier. They show the boot counter, a stable period that clears the counter, and the write of one selection record copy by the runtime. The choice of the copy a
 * power cut leaves (torn, old, new) is a host test of the boot over a fake card (`safe_mode/tests.rs`). A boot is one card image; the next boot runs on the card the last one left.
 * The reason of the safe-once flag (flag, core cause 0) is checked on the device in `services/providers.device.test.ts`.
 */

type BootInfo = Awaited<ReturnType<typeof bootInfo>>;
const E_SAFE_MODE = -44;
const SAFE_COUNTER = 1;
/** Modes of `test/dyn-crash` (`cfg/crash-after.bin`, byte 4). */
const CRASH_HANG_UI = 3;
const CRASH_RESET_IN_INIT = 4;
/** The modules of the power cut cards: code-only (no DSP part), since these tests run without the SHARC. `cut-selection.toml`. */
const CUT_MODULES: Record<Device, string[]> = { dt2: ['test/c-demo', 'test/entry-demo'], dn2: ['test/c-demo', 'test/entry-demo'], st: [] };
/** Scenario safe-late-fault: the stable period is shortened to 9,000 blocks; the module hangs the UI task 8,000 or 10,000 blocks in. */
const LATE = { stable: 9000, early: 8000, late: 10000 };
// the claimed voice rows are read from the ColdFire capacity ledger; the DSP part of a module is acknowledged by the link responder
const OPTIONS = { dsp: 'link', relaxFs: true, roots: RT, symbols: CARD_SYMBOLS } as const;

cardRigs('safe mode after a reset in init', OPTIONS, (h) => {
  test(
    'a module that resets the machine in its init: two boots never reach the UI loop, the third boots in safe mode',
    async () => {
      const fault = h.mod('test/dyn-crash', 'fault');
      const cfg = h.cfg('crash-after.bin', Buffer.concat([be32(0), Buffer.from([CRASH_RESET_IN_INIT])]));
      // Three boots of the fault card run inside this one reload; the no-progress watchdog sees each of them (`boot.icount`).
      // The wait takes the first boot that reaches the UI loop, safe or not: without the fault that is the first boot, and the case fails at once.
      await h.boot(await h.card({ modules: [fault, cfg], selection: [fault.name] }));
      await expectPollEmulated(
        h.session,
        async () => (await bootInfo(h.session, h.plan)).uiReached,
        (value) => expect(value).toBe(1),
        { emulatedMs: 300_000, message: 'a boot reaches the UI loop' },
      );
      const info = await bootInfo(h.session, h.plan);
      expect(info, 'the first boot to reach the UI loop is the third, in safe mode (counter 2)').toMatchObject({
        safe: 1,
        reason: SAFE_COUNTER,
        coreCause: 0,
        counter: 2,
      });
      expect(info.loaded, 'safe mode loaded no module').toBe(0);
      expect(info.allResults[0], 'and reported it').toBe(E_SAFE_MODE);
      expect(stateName(info.states[0]!), 'and skipped it').toBe('SKIPPED');
      await rpc(h.session, 'run.mode', { mode: 'paused' }); // the protocol read steps a paused emulator
      expect(
        poolOf(await h.usb(h.runtime, (dk) => dk.capacity()), 'machines.voice_rows')?.used ?? 0,
        'and claimed no voice row',
      ).toBe(0);
      expect((await introNow(h.session)).equals(safeFrame('counter')), 'the intro shows the 2 FAILED BOOTS frame').toBe(true);
      const rec = currentRecord(await h.records());
      expect(rec?.counter, 'the safe boot counted itself and its first UI-loop pass left the counter: only the stable period clears it').toBe(3);
      expect(rec?.paths, 'selection kept').toEqual([fault.name]);
    },
  );
});

cardRigs('safe mode', { ...OPTIONS, full: true }, (h) => {
  test(
    'a fresh card with no record: boots that never reach the stable period lead to safe mode (counter) from the first boot, and a stable session clears it',
    async () => {
      // No selection and no module: nothing of ours can hang the boot. What counts is a session that ends before its stable period (a power-off, a
      // firmware hang, a crash): the first boot creates the selection record and raises its counter, like every later one.
      let card = await h.card();
      for (const counter of [0, 1]) {
        await h.boot(card);
        const info = await h.ready();
        expect(info, `boot ${counter + 1} of a card with no record: not safe, counter ${counter}`).toMatchObject({ safe: 0, counter, count: 0 });
        expect(info.stable, 'its stable period has not ended when the power goes').toBe(0);
        expect(currentRecord(await h.records())?.counter, 'the record exists and holds the raised counter').toBe(counter + 1);
        card = await h.after(); // a power cycle: the card as the last boot left it
      }
      await h.boot(card);
      const safe = await h.ready(true);
      expect(safe, 'two boots without a stable period: the third is safe mode (counter 2)').toMatchObject({
        safe: 1,
        reason: SAFE_COUNTER,
        coreCause: 0,
        counter: 2,
      });
      expect((await introNow(h.session)).equals(safeFrame('counter')), 'the intro shows the 2 FAILED BOOTS frame').toBe(true);
      expect(currentRecord(await h.records())?.counter, 'the safe boot counted itself: its first UI-loop pass leaves the counter').toBe(3);
      await expectPollEmulated(
        h.session,
        async () => (await bootInfo(h.session, h.plan)).stable,
        (value) => expect(value).toBe(1),
        { emulatedMs: 120_000, message: 'the stable period of the safe boot ends' },
      );
      expect(currentRecord(await h.records())?.counter, 'the stable period of the safe boot clears the counter').toBe(0);

      // the next boot is not safe; a stable session leaves the counter at 0
      await h.boot(await h.after());
      const next = await h.ready();
      expect(next, 'the boot after the safe one is not safe').toMatchObject({ safe: 0, counter: 0 });
      await expectPollEmulated(
        h.session,
        async () => (await bootInfo(h.session, h.plan)).stable,
        (value) => expect(value, 'the session reaches its stable period').toBe(1),
        { emulatedMs: 120_000, message: 'the stable period ends' },
      );
      expect(currentRecord(await h.records())?.counter, 'a stable session clears the counter').toBe(0);
    },
  );

  for (const kind of ['early', 'late'] as const) {
    test(
      `a module that hangs the UI task ${kind} in a session: the boot counter and the stable period`,
      async () => {
        const mod = h.mod('test/dyn-crash', 'late');
        // a missing cfg file would never hang: every boot asserts `hung` below
        const after = h.cfg('crash-after.bin', Buffer.concat([be32(LATE[kind]), Buffer.from([CRASH_HANG_UI])]));
        let card = await h.card({ modules: [mod, after], selection: [mod.name], stableBlocks: LATE.stable });
        const ticks = planSymbol(h.plan, 'DKRT_STATE') + 8; // the runtime's UI-loop count
        const seen: { info: BootInfo; after: BootInfo; rec: ReturnType<typeof currentRecord>; hung: boolean }[] = [];
        for (let boot = 0; boot < 3; boot++) {
          const { session } = await h.boot(card);
          const first = await bootInfo(session, h.plan);
          await rpc(session, 'run.mode', { mode: 'paused' });
          const hung = await settleHang(session, ticks);
          seen.push({
            info: first,
            after: await bootInfo(session, h.plan),
            rec: currentRecord(await h.records()),
            hung,
          });
          if (boot < 2) card = await h.after(); // a power cycle: the card as the last boot left it
        }
        const summary = JSON.stringify(seen.map((s) => [s.info.counter, s.after.stable, s.rec?.counter, s.hung]));
        const counters = seen.map((s) => s.info.counter);
        if (kind === 'early') {
          for (const s of seen.slice(0, 2)) {
            expect(s.info, `boots 1 and 2 load the module ${summary}`).toMatchObject({ safe: 0, loaded: 1 });
            expect(s.hung, 'and the UI task hangs in it').toBe(true);
            expect(s.after.stable, 'the failure came before the stable period').toBe(0);
            expect(s.rec?.counter, 'the counter is raised at the start of each boot').toBe(s.info.counter + 1);
          }
          expect(counters, 'not cleared').toEqual([0, 1, 2]);
          const third = seen[2]!;
          expect(third.info, 'two bad boots in a row: safe mode (counter), no module').toMatchObject({
            safe: 1,
            reason: SAFE_COUNTER,
            coreCause: 0,
            loaded: 0,
          });
          expect(third.hung, 'the UI keeps running').toBe(false);
          expect(third.after.stable, 'the safe boot ran through the settle: its stable period is over').toBe(1);
          expect(third.rec?.counter, 'the safe boot counted itself and its stable period cleared the counter').toBe(0);
          expect(third.rec?.paths, 'selection kept').toEqual([mod.name]);
        } else {
          for (const s of seen) {
            expect(s.info, `every boot loads the module ${summary}`).toMatchObject({ safe: 0, loaded: 1 });
            expect(s.hung, 'and the UI task hangs in it').toBe(true);
            expect(s.after.stable, 'the stable period was over before the failure').toBe(1);
            expect(s.rec?.counter, 'the counter was cleared').toBe(0);
          }
          expect(counters, 'every boot starts at 0, no boot is safe').toEqual([0, 0, 0]);
        }
      },
    );
  }
});

cardRigs(
  'power cut between the selection record copies',
  { full: true, roots: RT, symbols: CARD_SYMBOLS },
  (h) => {
    const modules = () => CUT_MODULES[h.device].map((id, i) => h.mod(id, `m${i}`));

    test(
      'one copy written by the runtime: A new, B still empty, and the boot after the power cut loads the selection',
      async () => {
        const mods = modules();
        const { session } = await h.boot(await h.card({ modules: mods }));
        await h.ready();
        const r = await postRaw(
          session,
          h.plan,
          MAILBOX.SELECT_ONE,
          Buffer.from(`\0${mods.map((m) => m.name).join('\0')}\0\0`),
        );
        const recs = await h.records();
        expect(r).toBe(0);
        // The boot counted itself in the record on this card with no record (copy A, seq 1), and the stable-period clear may have written B (seq 2)
        // before this call; SELECT_ONE then wrote A only, with the next sequence number. So: A holds the selection and is the newer copy; B is either
        // still empty or the counter clear of the boot, which selects nothing.
        expect(recs[0]?.paths, 'A is new: it holds the selection').toEqual(mods.map((m) => m.name));
        expect(recs[0]?.seq, 'A is newer than anything the boot wrote').toBeGreaterThan(recs[1]?.seq ?? 1);
        expect(recs[1]?.paths ?? [], 'B is still empty, or the boot\'s counter clear (no selection)').toEqual([]);

        // A power cycle, not a restart: a restart writes its note into the other copy, with the selection, before the reset.
        const next = await h.boot(await h.after());
        await h.ready();
        expect(await bootInfoLoaded(next.session, h.plan), 'the selection survives the cut').toMatchObject({
          loaded: mods.length,
        });
      },
    );
  },
);
