// The host contract of the FX page helper (`tests/regression/runtime/fx-pages-ui.ts`): the float encodings, the kit array reads and pokes, the knob drive (`setRaw`, `minimum`,
// `maximum`), the key order that opens the effect pages and the C string read, over a fake daemon that models guest words and applies an encoder turn. The page state of the
// service (`pageState`, `expectNoPages`: service symbols) and the stock page pixels (`stockPages`: real screens) are left to the device check of this group
// (docs/TESTING.md "Helper contracts").
import { afterEach, expect, test } from 'vitest';
import { encoder } from '@digi/test-support';
import { bits, changed, cstring, masterEffectPage, knobFloat, mainPage, openPages, pageKit } from './fx-pages-ui.ts';
import type { FxProfile } from './fx-session.ts';
import { panelRig } from '../host/panel-rig.ts';

// The kit at 0x2000 (the word at 0x1000 points to it); its halfword array starts at +0x200, and knob 0 of row 0 is array index 4 (the high halfword of the word at 0x2208).
const profile = {
  fx: {
    kit_ptr: 0x1000,
    array_off: 0x200,
    tail_off: 12,
    value_indices: [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19],
  },
} as unknown as FxProfile;
const KNOB = 0x2208;

let rig: Awaited<ReturnType<typeof panelRig>> | undefined;
afterEach(async () => {
  await rig?.close();
  rig = undefined;
});

/** A kit whose knob 0 moves by 0x20 a detent (clamped to 0..0x7f00), as the page's knob does. */
const withKit = async ({ turnable = true } = {}) => {
  rig = await panelRig();
  const { daemon } = rig;
  daemon.words.set(0x1000, 0x2000);
  for (let at = 0x2200; at < 0x2240; at += 4) daemon.words.set(at, 0);
  daemon.words.set(KNOB, 0x0400_0000);
  if (turnable)
    daemon.on.set('input.turn', (p) => {
      const word = daemon.words.get(KNOB)!;
      const raw = Math.min(0x7f00, Math.max(0, (word >>> 16) + Number(p.detents) * 0x20));
      daemon.words.set(KNOB, ((raw << 16) | (word & 0xffff)) >>> 0);
    });
  return rig;
};

test('bits is the IEEE single of a number and knobFloat the page law of a raw knob value', () => {
  expect(bits(1)).toBe(0x3f800000);
  expect(bits(-2)).toBe(0xc0000000);
  expect(knobFloat(0)).toBe(0);
  expect(knobFloat(32512)).toBe(Math.fround(1.27));
  expect(knobFloat(16256)).toBe(Math.fround(Math.fround(1.27) * 0.5));
});

test('the kit reads the knob raw value and the array snapshot, pokes one cell, and `changed` names the cells that differ', async () => {
  const { rt, daemon } = await withKit();
  const kit = pageKit(rt, profile);
  expect(await kit.raw(0)).toBe(0x0400);
  daemon.words.set(0x2218, 0x0777_0000);
  expect(await pageKit(rt, profile, 1).raw(0)).toBe(0x0777);
  const before = await kit.snapshot();
  expect(before).toEqual([0, 0, 0, 0, 0x0400, 0]);
  await kit.poke(1, 0x00aa);
  const after = await kit.snapshot();
  expect(after).toEqual([0, 0x00aa, 0, 0, 0x0400, 0]);
  expect(changed(before, after)).toEqual([1]);
});

test('setRaw bursts eight detents twenty times far from the target, then one detent at a time, and ends within the window', async () => {
  const { rt, turns } = await withKit();
  const kit = pageKit(rt, profile);
  const got = await kit.setRaw('ENC A', 0, 0x3000 + 0x0400);
  expect(Math.abs(got - 0x3400)).toBeLessThanOrEqual(0x200);
  const detents = turns().map((t) => t.detents);
  expect(detents.slice(0, 40)).toEqual(Array(40).fill(8));
  expect(detents.slice(40).every((d) => d === 1)).toBe(true);
  expect(new Set(turns().map((t) => t.encoder))).toEqual(new Set([encoder('ENC A')]));
});

test('setRaw fails with the value it reached when the knob does not move', async () => {
  const { rt } = await withKit({ turnable: false });
  await expect(pageKit(rt, profile).setRaw('ENC A', 0, 0x0800 + 0x0400)).rejects.toThrow(
    'turning ENC A: value 1024, wanted 3072',
  );
});

test('minimum turns eighty bursts of -8 down to zero, maximum stops at the page maximum', async () => {
  const { rt, turns } = await withKit();
  const kit = pageKit(rt, profile);
  await kit.minimum('ENC A');
  expect(turns()).toHaveLength(80);
  expect(turns().every((t) => t.detents === -8)).toBe(true);
  expect(await kit.raw(0)).toBe(0);
  await kit.maximum('ENC A', 0);
  expect(await kit.raw(0)).toBe(0x7f00);
  // 640 detents of 0x20 reach 0x5000, so the page maximum 0x7f00 takes a second burst and no third
  expect(turns()).toHaveLength(80 + 160);
  expect(
    turns()
      .slice(80)
      .every((t) => t.detents === 8),
  ).toBe(true);
});

test('the send effect pages open on FUNC+FX, a master effect page is five DOWN further on FUNC+MOD, and the main page is NO', async () => {
  const { rt, presses, taps, keys, code } = await withKit();
  await openPages(rt);
  expect(presses()).toEqual([`down:${code('FUNC')}`, `tap:${code('FX')}`, `up:${code('FUNC')}`]);
  const from = taps().length;
  await masterEffectPage(rt);
  expect(taps().slice(from)).toEqual(keys('MOD', 'DOWN', 'DOWN', 'DOWN', 'DOWN', 'DOWN'));
  const main = taps().length;
  await mainPage(rt);
  expect(taps().slice(main)).toEqual(keys('NO'));
});

test('a C string is read from any alignment up to its NUL, and a string with no NUL fails', async () => {
  const { daemon, session } = await withKit();
  daemon.words.set(0x4000, 0x58414243);
  daemon.words.set(0x4004, 0x44004500);
  expect(await cstring(session, 0x4001)).toBe('ABCD');
  const text = 'twelve chars\0\0\0\0';
  for (let i = 0; i < text.length; i += 4)
    daemon.words.set(0x6000 + i, Buffer.from(text.slice(i, i + 4), 'latin1').readUInt32BE());
  expect(await cstring(session, 0x6000)).toBe('twelve chars');
  for (let at = 0x5000; at < 0x5100; at += 4) daemon.words.set(at, 0x41414141);
  await expect(cstring(session, 0x5000)).rejects.toThrow('unterminated FX page string at 5000');
});
