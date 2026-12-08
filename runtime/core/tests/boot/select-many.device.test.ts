import path from 'node:path';
import { expect, test } from 'vitest';
import { needPool } from '@digi/dk-session';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { E_NOMEM, geometryOf, packSynth } from '@digi/regression/runtime/synth.ts';
import { pollUntil } from '@digi/test-support';
import { SYMBOLS } from '../capacity/capacity-helpers.ts';

/**
 * More than eight modules: memory is the only module limit, so a selection of twenty small modules boots with every one ACTIVE. What only the firmware shows: the boot reads
 * the tail file past the head record's eight paths and loads them all, LOADS (version 3) and MODULES (the kinds form) page through all twenty (the replies hold fifteen and
 * fourteen records at most), CAPACITY counts twenty, and a live load whose memory is not there is refused with E_NOMEM and changes nothing. The paging, the masks and the
 * ledger at this size are unit and assembly tests of the runtime (`loads_v3`, `ModulesRequest`, `RecordMask`, `loader/tests/many_modules`).
 */

const STABLE_BLOCKS = 300;
const COUNT = 20;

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
