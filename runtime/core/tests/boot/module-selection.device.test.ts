import path from 'node:path';
import { expect, test } from 'vitest';
import { needPool, RuntimeEvents } from '@digi/dk-session';
import { bootInfo, CMD, postRaw } from '@digi/regression/runtime/guest-mailbox.ts';
import { currentRecord } from '@digi/regression/runtime/card-record.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { loadCode, stateName } from '@digi/regression/runtime/load-states.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { packSynth } from '@digi/regression/runtime/packsynth.ts';
import { E_NOMEM, geometryOf } from '@digi/regression/runtime/synth.ts';
import { pollUntil } from '@digi/test-support';
import { SYMBOLS } from '../capacity/capacity-helpers.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the USB SELECT writes the record the next boot of the real firmware reads and that boot reports every module of the selection loaded (MOD_LOAD); a selection of more than 8 paths on the real firmware's card (the head record keeps the first 8, the tail file is in the store, the next boot reads it and has a row for every path, a path not on the card is absent, E_NOT_FOUND, the same in DKRT_BOOT and LOADS, and a short SELECT writes the record without the tail bit); twenty selected modules, LOADS (version 3) and MODULES paged through every one, and a live load past memory refused with the loaded modules and the arena unchanged; the copy choice, the write order, the paging, masks and ledger at this size are unit and assembly tests of the runtime",
  dsp: 'zero',
  modules: ['digikit/debug', 'test/c-demo'],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded for its log: the events say when each module of the selection is in; its own behaviour is not asserted here',
    },
  ],
  plusdrive: true,
});

/**
 * The module selection on the firmware and its card: what the record, the tail file and the boot show that no host test can. The write order, the copy choice, the cut
 * cases, the paging, the masks and the ledger are unit and assembly tests of the runtime (`selection/draft`, `loads_v3`, `ModulesRequest`, `RecordMask`,
 * `loader/tests/many_modules`, and for the codes of a refused or failed module the assembly tests named in `refusal-table.ts`).
 *  - USB select: the USB `SELECT` command (`dk.select`, what `dk run` and `wb transfer` use) writes the selection record in both copies, and the next boot loads exactly those
 *    modules, in the selection's order (the mailbox path is boot-restart.device.test.ts).
 *  - More than eight paths: the head record keeps the first 8 and names the rest in a tail file of the store; the next boot reads the tail and has a row for every path (the
 *    paths whose files are not on the card are FAILED, absent: the real card backend says E_NOT_FOUND, and DKRT_BOOT in guest memory and LOADS agree). A SELECT of a short
 *    selection writes the record a runtime without tails writes; the one cut the mailbox can make (`SELECT_ONE`: the tail and one head) is read by a real boot.
 *  - Twenty modules: memory is the only module limit, so twenty small modules boot ACTIVE; LOADS (version 3) and MODULES page through all twenty, CAPACITY counts twenty, and a
 *    live load whose memory is not there is refused with E_NOMEM and changes nothing.
 */

const STABLE_BLOCKS = 300;
const COUNT = 20;

/** The set after the debug module: a code-only fixture with no DSP part and no service (as in reload.device.test.ts). */
const USB_MODULES = ['test/c-demo'];

cardRigs('USB select and restart', { dsp: 'zero', roots: RT, symbols: [...CARD_SYMBOLS] }, (h) => {
  test('SELECT over USB writes the selected modules as the record, and the next boot loads them', async () => {
    const debug = h.mod(DEBUG_MODULE);
    const set = USB_MODULES.map((id) => h.mod(id));
    const paths = [debug, ...set].map((m) => m.name);
    const rt = await h.load('select-usb', { modules: [debug, ...set], selection: [debug.name], stableBlocks: STABLE_BLOCKS });
    // the restart comes after the stable period: two short boots in a row start safe mode
    await pollUntil(rt.clock, () => bootInfo(rt.session, h.plan), (info) => info.stable === 1, {
      withinMs: 10_000,
      message: 'the first boot ends its stable period',
    });
    expect(currentRecord(await h.records())?.paths, 'the card selects the debug module alone').toEqual([debug.name]);

    await h.usb(rt, (dk) => dk.select(paths));
    expect(currentRecord(await h.records())?.paths, 'the USB SELECT wrote the selected paths to the record').toEqual(paths);

    const next = await h.restart(rt);
    // the new boot's log is read over the stepped protocol (the rig's daemon is paused)
    await h.usb(next, async (dk) => {
      const events = new RuntimeEvents(dk, dk.clock);
      await events.listen({ fromBoot: true });
      await events.untilModulesActive(paths.length, { withinMs: 120_000, dsp: false });
    });
    expect(currentRecord(await h.records())?.paths, 'the boot kept the record').toEqual(paths);
  });
});

const TAIL_SLOT_0 = 'digikit/selection.0';
/** Record `flags` bit 2: the head names a tail. */
const FLAG_TAIL = 4;

const names = (n: number, from = 0) => Array.from({ length: n }, (_, i) => `modules/test/long-${from + i}.dkm`);

/** The paths of a tail file (`dkrt_sdk::sel_tail`): count at byte 8, then 56 bytes a path from byte 16. */
function tailPaths(bytes: Uint8Array): string[] {
  const b = Buffer.from(bytes);
  return Array.from({ length: b.readUInt32BE(8) }, (_, k) => {
    const raw = b.subarray(16 + 56 * k, 16 + 56 * (k + 1));
    return raw.subarray(0, raw.indexOf(0)).toString();
  });
}

// uploads: the tail file is a store write (the rig's card-write check then allows the store range)
cardRigs('selection of more than 8 paths', { dsp: 'zero', roots: RT, symbols: [...CARD_SYMBOLS], uploads: true }, (h) => {
  test('SELECT of 10 paths writes a head of 8 and a tail of 2, the next boot has a row for all 10, and SELECT of 2 writes the v1 record', async () => {
    const debug = h.mod(DEBUG_MODULE);
    const paths = [debug.name, ...names(9)];
    const rt = await h.load('select-long', { modules: [debug], selection: [debug.name], stableBlocks: STABLE_BLOCKS });
    // the restart comes after the stable period: two short boots in a row start safe mode
    await pollUntil(rt.clock, () => bootInfo(rt.session, h.plan), (info) => info.stable === 1, {
      withinMs: 10_000,
      message: 'the first boot ends its stable period',
    });

    let tail: string[] = [];
    await h.usb(rt, async (dk) => {
      await dk.select(paths);
      tail = tailPaths((await dk.read(TAIL_SLOT_0, 0, 4096)).bytes);
    });
    const head = currentRecord(await h.records());
    expect(head?.paths, 'the head holds the first 8 paths').toEqual(paths.slice(0, 8));
    expect((head?.flags ?? 0) & FLAG_TAIL, 'and names a tail').toBe(FLAG_TAIL);
    expect(tail, 'the tail file holds the rest').toEqual(paths.slice(8));

    const next = await h.restart(rt);
    await h.usb(next, async (dk) => {
      const rows = await dk.loadStates();
      expect(rows.map((m) => m.index), 'the boot read the tail and has a row for every path: 10, past the head record\'s 8').toEqual(
        Array.from({ length: 10 }, (_, i) => i),
      );
      expect(rows[0]!.state, 'the debug module on the card loaded').toBe('ACTIVE');
      // a path that is not on the card is absent for the real card backend (E_NOT_FOUND), not a read error, and DKRT_BOOT in guest memory and LOADS say the same
      expect(rows.slice(1).map((m) => [m.state, m.result]), 'the nine paths whose files are not on the card are FAILED, absent').toEqual(
        Array(9).fill(['FAILED', loadCode('E_NOT_FOUND')]),
      );
      const info = await bootInfo(next.session, h.plan);
      expect([info.states.map(stateName), info.results], 'DKRT_BOOT and LOADS agree on every row').toEqual([rows.map((m) => m.state), rows.map((m) => m.result)]);
    });

    await pollUntil(next.clock, () => bootInfo(next.session, h.plan), (info) => info.stable === 1, {
      withinMs: 20_000,
      message: 'the second boot ends its stable period',
    });
    const short = [debug.name, names(1)[0]!];
    await h.usb(next, (dk) => dk.select(short));
    const v1 = currentRecord(await h.records());
    expect(v1?.paths, 'the short selection is the record').toEqual(short);
    expect(v1?.flags, 'with no tail bit, as a runtime without tails writes it').toBe(0);
  });

  test('a cut after the tail and one head (SELECT_ONE) leaves a new selection that the boot reads whole', async () => {
    const debug = h.mod(DEBUG_MODULE);
    // one-character paths: the mailbox argument is 96 bytes
    const paths = [debug.name, ...Array.from({ length: 8 }, (_, i) => String.fromCharCode(97 + i))];
    const rt = await h.load('select-long-cut', { modules: [debug], selection: [debug.name], stableBlocks: STABLE_BLOCKS });
    await pollUntil(rt.clock, () => bootInfo(rt.session, h.plan), (info) => info.stable === 1, {
      withinMs: 10_000,
      message: 'the first boot ends its stable period',
    });
    const status = await postRaw(rt.session, h.plan, CMD.SELECT_ONE, Buffer.from(`\0${paths.join('\0')}\0\0`));
    expect(status, 'the tail and copy A were written').toBe(0);
    const [a, b] = await h.records();
    expect((a?.flags ?? 0) & FLAG_TAIL, 'copy A names the tail').toBe(FLAG_TAIL);
    expect(b?.flags ?? 0, 'copy B is the old record').toBe(0);

    const next = await h.restart(rt);
    await h.usb(next, async (dk) => {
      expect((await dk.loadStates()).length, 'the boot chose the new copy and read its tail: a row for each of the 9 paths').toBe(9);
    });
  });
});

cardRigs('selection of more than 8 modules', { dsp: 'zero', roots: RT, symbols: SYMBOLS, uploads: true }, (rig) => {
  test('20 selected modules boot ACTIVE and page through LOADS and MODULES, and a live load past memory is E_NOMEM', async () => {
    await rig.first();
    const g = geometryOf(rig.device, rig.plan);
    const dir = path.join(rig.artifacts, 'many');
    const files: { name: string; file: string }[] = [];
    for (let i = 0; i < COUNT; i++)
      files.push({ name: `modules/many-${i}.dkm`, file: await packSynth(rig.device, { name: `many/m${i}` }, dir, `${i}.dkm`) });
    // a bss as large as the arena: it fits no memory that 20 modules left
    const big = { name: 'modules/many-big.dkm', file: await packSynth(rig.device, { name: 'many/big', bss: g.arenaBytes - 16 }, dir, 'big.dkm') };

    const rt = await rig.load('select-many', { modules: [...files, big], selection: [files[0]!.name], stableBlocks: STABLE_BLOCKS });
    // the restart comes after the stable period: two short boots in a row start safe mode
    await pollUntil(rt.clock, () => bootInfo(rt.session, rig.plan), (info) => info.stable === 1, {
      withinMs: 10_000,
      message: 'the first boot ends its stable period',
    });
    await rig.usb(rt, (dk) => dk.select(files.map((f) => f.name)));
    const next = await rig.restart(rt);

    await rig.usb(next, async (dk) => {
      const states = await dk.loadStates();
      expect(
        states.map((m) => [m.index, m.name, m.state]),
        'LOADS lists the 20 modules, past the first page of 15 and past the old 8',
      ).toEqual(files.map((_, i) => [i, `many-${i}.dkm`, 'ACTIVE']));
      const modules = await dk.modules();
      expect(
        modules.map((m) => [m.index, m.name]),
        'MODULES pages through all 20 by record number',
      ).toEqual(files.map((_, i) => [i, `many/m${i}`]));
      const before = await dk.capacity();
      expect(needPool(before, 'core.modules'), 'CAPACITY counts all 20 against the ceiling').toMatchObject({ used: COUNT, limit: g.modules });
      expect(needPool(before, 'core.selection').used, 'and the 20 paths of the selection').toBe(COUNT);

      const end = await dk.loadAndWait(big.name);
      expect(end, 'a live load whose memory is not there is refused for want of memory and nothing was torn down').toEqual({ result: E_NOMEM, unloaded: false });
      const after = await dk.capacity();
      expect(
        [needPool(after, 'core.modules').used, needPool(after, 'core.arena').used],
        'the refused load left the modules and the arena as they were',
      ).toEqual([COUNT, needPool(before, 'core.arena').used]);
      expect((await dk.loadStates()).filter((m) => m.state === 'ACTIVE'), 'every module is still ACTIVE').toHaveLength(COUNT);
    });
  });
});
