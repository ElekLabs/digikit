// The host contract of the FX track-page helper and the two panel verbs (`tests/regression/runtime/fx-track-ui.ts`, `panel-ops.ts`): the guest halfword reads and pokes, the Sound
// addresses, the amount a turn reaches and the key order of the track and kit menus, driven over a fake daemon that models guest words and applies an encoder turn. A real
// note capture (`trackNote`: PCM) and the real screens are left to the device check of this group (docs/TESTING.md "Helper contracts").
import { afterEach, expect, test } from 'vitest';
import { encoder, MS } from '@digi/test-support';
import { fakeMenu } from '@digi/test-support/fakes/fake-menu';
import {
  amountShown,
  halfword,
  kitMenu,
  kitSlotOne,
  pokeHalfword,
  selectTrack,
  setAmount,
  soundImage,
  soundWordAddress,
} from '../runtime/fx-track-ui.ts';
import { panelKey, panelTurn } from '../runtime/panel-ops.ts';
import type { FxProfile } from '../runtime/fx-session.ts';
import { panelRig } from './panel-rig.ts';

test('Sound halfwords preserve both bytes at odd and cross-word addresses', async () => {
  const memory = new Map([
    [0x100, 0x81234567],
    [0x104, 0x89abcdef],
  ]);
  const { session } = fakeMenu((address) => memory.get(address));
  expect(await halfword(session, 0x100)).toBe(0x8123);
  expect(await halfword(session, 0x101)).toBe(0x2345);
  expect(await halfword(session, 0x102)).toBe(0x4567);
  expect(await halfword(session, 0x103)).toBe(0x6789);
  expect(await halfword(session, 0x105)).toBe(0xabcd);
});

test('Sound halfwords at addresses from 0x80000000 up read unsigned word addresses', async () => {
  const memory = new Map([
    [0x80005e60, 0x81234567],
    [0x80005e64, 0x89abcdef],
  ]);
  const { session, memPeek } = fakeMenu((address) => (address >= 0 ? memory.get(address) : null));
  expect(await halfword(session, 0x80005e62)).toBe(0x4567);
  expect(await halfword(session, 0x80005e63)).toBe(0x6789);
  expect(memPeek).toHaveBeenCalledWith(0x80005e64);
});

// A kit at 0x2000 (pointed to by the word at 0x1000); the Sound array of a track starts at kit + 0x100 + 0x40 * track, its halfwords at +0x14.
const profile = {
  fx: { kit_ptr: 0x1000, sound_off: 0x100, sound_stride: 0x40, send_indices: [3, 5] },
} as unknown as FxProfile;

let rig: Awaited<ReturnType<typeof panelRig>> | undefined;
afterEach(async () => {
  await rig?.close();
  rig = undefined;
});

const withKit = async () => {
  rig = await panelRig();
  rig.daemon.words.set(0x1000, 0x2000);
  for (let at = 0x2100; at < 0x2180; at += 4) rig.daemon.words.set(at, 0x10000000 + at);
  return rig;
};

test('a halfword inside one word goes in one poke that keeps its neighbour; one across two words takes two pokes', async () => {
  const { daemon, session } = await withKit();
  daemon.words.set(0x3000, 0xaabbccdd);
  await pokeHalfword(session, 0x3001, 0x1234);
  expect(daemon.words.get(0x3000)).toBe(0xaa1234dd);
  expect(daemon.of('mem.cf.poke')).toHaveLength(1);
  daemon.words.set(0x3004, 0x11223344);
  await pokeHalfword(session, 0x3003, 0xbeef);
  expect(daemon.words.get(0x3000)).toBe(0xaa1234be);
  expect(daemon.words.get(0x3004)).toBe(0xef223344);
  expect(daemon.of('mem.cf.poke')).toHaveLength(3);
  expect(await halfword(session, 0x3003)).toBe(0xbeef);
});

test('the Sound address and image follow the kit pointer, the track stride and the word array start', async () => {
  const { session } = await withKit();
  expect(await soundWordAddress(session, profile, 1, 4)).toBe(0x2000 + 0x100 + 0x40 + 0x14 + 8);
  const image = await soundImage(session, profile, 0);
  expect(image).toHaveLength(0x20);
  expect(image.slice(0, 2)).toEqual([0x1000, 0x2100]);
  expect(image[(0x211a - 0x2100) / 2]).toBe(0x2118);
});

test('the amount shown is the high byte of the cell halfword of the send index', async () => {
  const { daemon, session } = await withKit();
  daemon.words.set(0x2118, 0x0000_2a7f);
  expect(await amountShown(session, profile, 0)).toBe(0x2a);
  daemon.words.set(0x211c, 0x0000_0500);
  expect(await amountShown(session, profile, 0, 1)).toBe(0x05);
});

/** The encoder moves the amount (the high byte of the halfword at 0x211a) by its detents, as the firmware's send knob does. */
const knob = (daemon: Awaited<ReturnType<typeof withKit>>['daemon']) =>
  daemon.on.set('input.turn', (p) => {
    const word = daemon.words.get(0x2118)!;
    daemon.words.set(0x2118, ((word & 0xffff0000) | ((((word & 0xffff) >> 8) + p.detents) << 8)) >>> 0);
  });

test('setAmount turns in fast bursts while the error is large, then one detent at a time, and stops on the wanted amount', async () => {
  const { daemon, session, rt, turns } = await withKit();
  daemon.words.set(0x2118, 0);
  knob(daemon);
  await setAmount(rt, profile, 'ENC A', 0, 30);
  expect(await amountShown(session, profile, 0)).toBe(30);
  expect(turns().map((t) => t.detents)).toEqual([8, 8, 8, 8, -1, -1]);
  expect(new Set(turns().map((t) => t.encoder))).toEqual(new Set([encoder('ENC A')]));
  const before = turns().length;
  await setAmount(rt, profile, 'ENC A', 0, 30);
  expect(turns()).toHaveLength(before);
});

test('setAmount fails with what the page shows when the turns do not reach the amount', async () => {
  const { daemon, rt } = await withKit();
  daemon.words.set(0x2118, 0x0000_0300);
  await expect(setAmount(rt, profile, 'ENC B', 0, 40)).rejects.toThrow('turning ENC B: shows 3, wanted 40');
});

test('the track and kit menus press their keys in order, the track key held for its chord', async () => {
  const { rt, keys, presses, taps, code } = await withKit();
  await selectTrack(rt, 3);
  expect(presses()).toEqual([`down:${code('TRK')}`, `tap:${code('TRIG 3')}`, `up:${code('TRK')}`]);
  const from = taps().length;
  await kitMenu(rt, 2);
  expect(taps().slice(from)).toEqual(keys('PRESET', 'RIGHT', 'UP', 'UP', 'DOWN', 'DOWN'));
  const slot = taps().length;
  await kitSlotOne(rt);
  expect(taps().slice(slot)).toEqual(keys('UP', 'UP', 'UP', 'UP'));
});

test('panelTurn sends the turn then lets the firmware settle; panelKey presses and releases through the session key table', async () => {
  const { daemon, rt, session, turns, code } = await withKit();
  const at = daemon.elapsed;
  await panelTurn(rt, 'ENC C', -3, 80);
  expect(turns()).toEqual([{ encoder: encoder('ENC C'), detents: -3 }]);
  expect(daemon.elapsed - at).toBeGreaterThanOrEqual(90 * MS);
  await panelKey(session, 'FUNC', true);
  await panelKey(session, 'FUNC', false);
  expect(daemon.of('input.button').map((c) => [c.params.code, c.params.down])).toEqual([
    [code('FUNC'), true],
    [code('FUNC'), false],
  ]);
});
