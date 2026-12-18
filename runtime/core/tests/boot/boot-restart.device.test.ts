import { expect, test } from 'vitest';
import { bootInfo, bootInfoLoaded, CMD as MAILBOX, pokeWord, setSelection } from '@digi/regression/runtime/guest-mailbox.ts';
import { currentRecord } from '@digi/regression/runtime/card-record.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import type { CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { FULL_TIER } from '@digi/regression/runtime/devices.ts';
import { pollUntil } from '@digi/test-support';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { dynType } from '@digi/regression/runtime/machine-type.ts';
import { voiceRows } from '@digi/regression/runtime/voice-rows.ts';
import { needPool } from '@digi/dk-session';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { RING_SYMBOLS, ringEvents } from '@digi/regression/runtime/runtime-menu.ts';
import { cardStore } from '@digi/regression/runtime/device-data.ts';
import { settingsMailbox } from '@digi/regression/runtime/settings-mailbox.ts';

/**
 * Select, restart, boot (the `restart` part of the Python boot proof `pk_dkrt_boot`). A card with an empty selection boots with no module.
 * The mailbox SELECT writes both record copies at seq 2. The mailbox restart (`dkrt_restart`) and the emulator's soft reset boot the same
 * card again: the module loads and claims its DSP voice rows. Selecting nothing and restarting frees the rows (full tier).
 *
 * The restart note (`dk/restart`, docs/design/digikit-store.md "The restart note"): the boot after the restart settles it as `RESTART_SETTLED` outcome 1 (the reset worked: RSR shows a software reset); a power-on
 * start that finds a note left open settles it as outcome 2 at warn level. The register values are the emulator's model (`machine::board::RSR_*`); only a device shows the chip's own.
 *
 * DSP 'link': the claimed rows are read from the ColdFire capacity ledger (`machines.voice_rows`), and a module's DSP part is acknowledged
 * by the link responder; no DSP state is asserted.
 */

const MODULES = { dt2: ['test/sine'], dn2: ['test/dyn-dn2', 'test/sine'], st: [] } as const;
/** DSP voice rows: test/sine; on DN2 also test/dyn-dn2 (it carries the DSP of test/sine). */
const VOICES = { dt2: 1, dn2: 2, st: 0 } as const;
/** The stable period of the proof's records (DSP blocks): short, so the UI loop clears the boot counter within the settle time. */
const STABLE_BLOCKS = 300;
/** `RESTART_SETTLED` outcomes, `RCM.RSR` values and the mailbox restart's reason (`restart_note.rs`). */
const WORKED = 1;
const NEVER_CAME_BACK = 2;
const RSR_SOFT = 0x20;
const RSR_POWER_ON = 0x08;
const REASON_MAILBOX = 3;
const NOTE_MAGIC = 0x5253_5431;
const L_WARN = 1;
/** Failure bound, in emulated ms, of the wait for the new boot's first UI-loop pass (the wait ends when `ui_reached` is 1; the stable period of 300 DSP blocks is about 0.9 s). */
const UI_WITHIN_MS = 10_000;

/** The cases, once for each rig below (the one-device `cardRigs` calls at the end of the file). */
const cases = (h: CardRig) => {
    test(
      'select through the mailbox, restart: the next boot loads it; select nothing, restart: it is gone',
      async () => {
        const mods = MODULES[h.device].map((id, i) => h.mod(id, `m${i}`));
        const paths = mods.map((m) => m.name);
        // The card holds the modules in its store but selects none.
        const rt = await h.boot(await h.card({ modules: mods, selection: [], stableBlocks: STABLE_BLOCKS }));
        const { session } = rt;
        await h.ready();
        const b0 = await bootInfoLoaded(session, h.plan);
        expect(b0, 'a card with an empty selection boots with no module').toMatchObject({
          count: 0,
          loaded: 0,
          safe: 0,
          seq: 1,
        });

        // The card's record is seq 1, counter 0, no selection. The boot raised the counter into copy B (seq 2, counter 1); the stable period (300 blocks
        // here) then wrote the clear into copy A (seq 3, counter 0). Wait until that has landed, then the record is known exactly.
        await pollUntil(rt.clock, () => bootInfo(session, h.plan), (info) => info.stable === 1, {
          withinMs: UI_WITHIN_MS,
          message: 'the first boot ends its stable period',
        });
        const before = await h.records();
        expect(
          before.map((r) => r && [r.seq, r.counter, r.paths.length]),
          'A holds the cleared counter (seq 3), B the raised one (seq 2)',
        ).toEqual([[3, 0, 0], [2, 1, 0]]);

        expect(await setSelection(session, h.plan, paths), 'the mailbox selection answers 0').toBe(0);
        const recs = await h.records();
        expect(recs[0], 'both copies hold the selection').not.toBeNull();
        expect(recs[0], 'the same sequence number: the copies are equal').toEqual(recs[1]);
        expect(recs[0]?.paths).toEqual(paths);
        expect([recs[0]?.seq, recs[0]?.counter], 'the selection write took seq 4 and kept the cleared counter').toEqual([4, 0]);

        /** `dkrt_restart` (mailbox command), then the emulator's soft reset; returns when the new boot has read the record's sequence number and its stable period has ended (`stable`, set in the branch that clears the boot counter). */
        const restart = async (selected: number) => {
          const seq = currentRecord(await h.records())?.seq;
          await pokeWord(session, planSymbol(h.plan, 'DKRT_MAILBOX'), MAILBOX.RESTART);
          await h.waitReset();
          await pollUntil(
            rt.clock,
            () => bootInfo(session, h.plan),
            (info) => info.seq === seq && info.stable === 1,
            { withinMs: UI_WITHIN_MS, message: `the new boot (record seq ${seq}) ends its stable period` },
          );
          return bootInfoLoaded(session, h.plan, selected);
        };

        // the protocol read needs a paused emulator; the run goes on afterwards
        const voiceRowsUsed = async () => {
          if (h.device === 'st') return 0; // the Syntakt loads no machines service: no rows to count
          await rpc(session, 'run.mode', { mode: 'paused' });
          try {
            return needPool(await h.usb(rt, (dk) => dk.capacity()), 'machines.voice_rows').used;
          } finally {
            await rpc(session, 'run.mode', { mode: 'free' });
          }
        };
        const b1 = await restart(mods.length);
        expect(b1, `the next boot loads it (results ${b1.results.join(',')})`).toMatchObject({
          loaded: mods.length,
        });
        const settled = await ringEvents(session, h.plan, 'RESTART_SETTLED');
        expect(
          settled.map((e) => ({ outcome: e.args[0], reason: e.args[1], seq: e.args[2], rsr: e.args[4] })),
          'the restart left a note and this boot settled it: it came back (a software reset), asked by the mailbox, from the record of the boot before (seq 1)',
        ).toEqual([{ outcome: WORKED, reason: REASON_MAILBOX, seq: 1, rsr: RSR_SOFT }]);
        expect((settled[0]!.flags >> 1) & 7, 'at info level').not.toBe(L_WARN);
        expect(b1.seq, 'and starts from the record the selection write left').toBe(4);
        expect(b1.results, 'every module result is 0').toEqual(Array(mods.length).fill(0));
        // the ColdFire capacity ledger counts the claimed rows: the DSP registry is not read
        expect(await voiceRowsUsed(), 'its voice rows are claimed').toBe(VOICES[h.device]);
        // the type word of a row is a registry word the ColdFire writes, so the DSP memory shadow holds it (the DSP writes words 10 to 13 only)
        const rows = VOICES[h.device] > 0 ? await voiceRows(session, h.plan, VOICES[h.device]) : [];
        const assigned =
          h.device === 'st'
            ? []
            : h.device === 'dt2'
            ? [await dynType(session, h.plan, 'test/sine', 'sine')]
            : [
                await dynType(session, h.plan, 'test/dyn-dn2', 'dyn_pluck'),
                await dynType(session, h.plan, 'test/sine', 'sine'),
              ];
        expect(
          rows.map(([type]) => type).toSorted(),
          `the voice rows have the assigned types: ${JSON.stringify(rows)}`,
        ).toEqual([...assigned].toSorted());
        expect(currentRecord(await h.records())?.counter, 'the UI loop of the new boot cleared the counter').toBe(0);

        if (FULL_TIER) {
          expect(await setSelection(session, h.plan, []), 'select nothing').toBe(0);
          const b2 = await restart(0); // nothing selected: the settle expects no modules, not the earlier count
          expect(b2.count, 'the boot after that loads nothing').toBe(0);
          expect(await voiceRowsUsed(), 'and the voice rows are free').toBe(0);
        }
      },
    );

    test('a power-on start that finds an open note warns that the restart never came back', async () => {
      const rt = await h.boot(await h.card({ modules: [], selection: [], stableBlocks: STABLE_BLOCKS }));
      const { session } = rt;
      await h.ready();
      expect(await ringEvents(session, h.plan, 'RESTART_SETTLED'), 'a cold start with no note logs nothing').toEqual([]);
      // a restart that never came back leaves exactly this on the card: the note, written, and no software reset after it
      const note = Buffer.alloc(16);
      [NOTE_MAGIC, 3, 41, 0x0001_0203].forEach((w, i) => note.writeUInt32BE(w, 4 * i));
      const mb = settingsMailbox(session, h.plan);
      h.allowStoreWrites([cardStore(h.device).setA, cardStore(h.device).setB]); // the note goes to the settings copies on purpose
      expect(await mb.put('dk/restart', note), 'the note is put').toBe(0);
      expect(await mb.flush(), 'and written to the card').toBe(0);
      const left = await h.after('open-note');
      const rt2 = await h.boot(left);
      await h.ready();
      const settled = await ringEvents(rt2.session, h.plan, 'RESTART_SETTLED');
      expect(
        settled.map((e) => ({ outcome: e.args[0], reason: e.args[1], seq: e.args[2], version: e.args[3], rsr: e.args[4] })),
        'the power-on boot reports the restart that never came back, with its reason, record seq and runtime version',
      ).toEqual([{ outcome: NEVER_CAME_BACK, reason: 3, seq: 41, version: 0x0001_0203, rsr: RSR_POWER_ON }]);
      expect((settled[0]!.flags >> 1) & 7, 'at warn level').toBe(L_WARN);
      expect(await settingsMailbox(rt2.session, h.plan).get('dk/restart'), 'and the note is settled').toEqual([-68, Buffer.alloc(0)]);
    });
};

cardRigs(
  'boot restart',
  { dsp: 'link', devices: ['dt2', 'dn2'], roots: RT, symbols: [...CARD_SYMBOLS, 'voices.rows', 'dyndsp_info', ...RING_SYMBOLS] },
  cases,
);
// The Syntakt boots cold (no DSP, no machines service): the restart, the note and its settle are the same code path; the voice rows are not there to read.
cardRigs('boot restart', { dsp: 'cold', devices: ['st'], roots: RT, symbols: [...CARD_SYMBOLS, ...RING_SYMBOLS] }, cases);
