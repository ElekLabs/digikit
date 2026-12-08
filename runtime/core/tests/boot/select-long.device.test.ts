import { expect, test } from 'vitest';
import { bootInfo, CMD, postRaw } from '@digi/regression/runtime/guest-mailbox.ts';
import { currentRecord } from '@digi/regression/runtime/card-record.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { pollUntil } from '@digi/test-support';
import { RuntimeEvents } from '@digi/dk-session';

/**
 * A selection of more than 8 paths: what only the firmware and its card show. The head record keeps the first 8 paths and names the rest in a tail file of the store; the next boot
 * reads the tail and says what it could not load (`SEL_LONG`: the paths the record names, the rows this boot has, the tail's status); a SELECT of a short selection writes the record
 * a runtime without tails writes. The write order, the choice between copies and the cut cases are unit tests of the runtime (`selection/draft`); here, the one cut that the mailbox
 * can make (`SELECT_ONE`: the tail and one head) is read by a real boot.
 * The card holds the debug module (its log is what shows the boot) and selects it alone. The other paths are not on the card: only the record is under test.
 */

const STABLE_BLOCKS = 300;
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
  test('SELECT of 10 paths writes a head of 8 and a tail of 2, the next boot says it loaded 8 of 10, and SELECT of 2 writes the v1 record', async () => {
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
      const events = new RuntimeEvents(dk, dk.clock);
      await events.listen({ fromBoot: true });
      const long = await events.until('SEL_LONG', undefined, { withinMs: 120_000 });
      expect([Number(long.fields.selected), Number(long.fields.loaded), Number(long.fields.tail_status)], 'the boot read the tail and loads what it has rows for').toEqual([10, 8, 0]);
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
      const events = new RuntimeEvents(dk, dk.clock);
      await events.listen({ fromBoot: true });
      const long = await events.until('SEL_LONG', undefined, { withinMs: 120_000 });
      expect([Number(long.fields.selected), Number(long.fields.tail_status)], 'the boot chose the new copy and read its tail').toEqual([9, 0]);
    });
  });
});
