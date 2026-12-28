// The LOADS reply in words (src/loads.ts): the versions of the record, one state each, and the text of every refusal.
import { expect, test } from 'vitest';
import { LOAD_STATE, LOAD_STATUS } from '../src/gen_proto.ts';
import { moduleReason, moduleStateText, parseLoads, parseLoadsPage, type ModuleState } from '../src/loads.ts';
import { be32 } from '../src/bytes.ts';

const fixed = (s: string, n: number) => Uint8Array.from({ length: n }, (_, i) => s.charCodeAt(i) || 0);
const cat = (...p: Uint8Array[]) => Uint8Array.from(p.flatMap((x) => [...x]));

const v2 = (m: { name: string; result: number; state: number; detail?: [number, number]; needs?: string }) =>
  cat(
    be32(m.result >>> 0),
    Uint8Array.of(m.state, 0, 0, 0),
    be32(m.detail?.[0] ?? 0),
    be32(m.detail?.[1] ?? 0),
    fixed(m.needs ?? '', 12),
    fixed(m.name, 28),
  );
const v1 = (m: { name: string; result: number; needs?: string }) =>
  cat(be32(m.result >>> 0), fixed(m.needs ?? '', 12), fixed(m.name, 28));
const state = (name: string) => LOAD_STATE.find(([, n]) => n === name)![0];
const code = (name: string) => LOAD_STATUS.find(([, n]) => n === name)![0];

test('a version 2 reply gives every module its state, code, detail and needs', () => {
  const body = cat(
    Uint8Array.of(2, 5),
    v2({ name: 'pluck.dkm', result: 0, state: state('ACTIVE') }),
    v2({ name: 'big.dkm', result: code('E_PLAN_FIT'), state: state('REFUSED'), detail: [6, 0] }),
    v2({ name: 'usb-fast.dkm', result: code('E_IMPORT'), state: state('FAILED'), needs: 'usb-bulk' }),
    v2({ name: 'fx.dkm', result: 1, state: state('DSP_LOADING') }),
    v2({ name: 'old.dkm', result: 0, state: state('UNLOADED') }),
  );
  expect(parseLoads(body)).toEqual([
    { index: 0, name: 'pluck.dkm', state: 'ACTIVE', result: 0, detail: [0, 0] },
    { index: 1, name: 'big.dkm', state: 'REFUSED', result: -78, detail: [6, 0] },
    { index: 2, name: 'usb-fast.dkm', state: 'FAILED', result: -7, detail: [0, 0], needs: 'usb-bulk' },
    { index: 3, name: 'fx.dkm', state: 'DSP_LOADING', result: 1, detail: [0, 0] },
    { index: 4, name: 'old.dkm', state: 'UNLOADED', result: 0, detail: [0, 0] },
  ]);
});

test('a version 3 page numbers its modules from its start and says how many the selection has', () => {
  const body = cat(
    Uint8Array.of(3, 12, 9, 2),
    v2({ name: 'nine.dkm', result: 0, state: state('ACTIVE') }),
    v2({ name: 'ten.dkm', result: code('E_PLAN_FIT'), state: state('REFUSED'), detail: [6, 0] }),
  );
  expect(parseLoadsPage(body)).toEqual({
    total: 12,
    start: 9,
    states: [
      { index: 9, name: 'nine.dkm', state: 'ACTIVE', result: 0, detail: [0, 0] },
      { index: 10, name: 'ten.dkm', state: 'REFUSED', result: -78, detail: [6, 0] },
    ],
  });
});

test('a version 1 reply gets the state its code implies', () => {
  const body = cat(
    Uint8Array.of(1, 5),
    v1({ name: 'a.dkm', result: 0 }),
    v1({ name: 'b.dkm', result: 1 }),
    v1({ name: 'c.dkm', result: code('E_SAFE_MODE') }),
    v1({ name: 'd.dkm', result: code('E_PLAN_KEY') }),
    v1({ name: 'e.dkm', result: code('E_INIT') }),
  );
  expect(parseLoads(body).map((m) => m.state)).toEqual(['ACTIVE', 'DSP_LOADING', 'SKIPPED', 'REFUSED', 'FAILED']);
});

test('an unknown version, an unknown state and a short reply are errors', () => {
  expect(() => parseLoads(Uint8Array.of(3, 0))).toThrow(/version 3/);
  expect(() => parseLoadsPage(Uint8Array.of(2, 0, 0, 0))).toThrow(/version 2/);
  expect(() => parseLoadsPage(cat(Uint8Array.of(3, 9, 0, 2), v2({ name: 'x', result: 0, state: 5 })))).toThrow(/short/);
  expect(() => parseLoads(cat(Uint8Array.of(2, 1), v2({ name: 'x', result: 0, state: 99 })))).toThrow(/state 99/);
  expect(() => parseLoads(Uint8Array.of(2, 1, 0))).toThrow(/short/);
});

const mod = (over: Partial<ModuleState>): ModuleState => ({
  index: 0,
  name: 'm.dkm',
  state: 'REFUSED',
  result: 0,
  detail: [0, 0],
  ...over,
});

test('each refusal of the boot plan says what to change, in words about the module', () => {
  // a pool that is short names the pool, by the host's words when it has them and by hash when it has not
  expect(moduleReason(mod({ result: code('E_PLAN_FIT'), detail: [0x5e77, 0xb001] }))).toBe(
    'no room: pool 0xb001 of 0x5e77 is full (what is short is held by its owner)',
  );
  const names = (owner: number, name: number) => (owner === 0x5e77 && name === 0xb001 ? 'the effect slots' : undefined);
  expect(moduleStateText(mod({ result: code('E_PLAN_FIT'), detail: [0x5e77, 0xb001] }), undefined, names)).toBe(
    'm refused: no room: the effect slots is full (what is short is held by its owner)',
  );
  expect(moduleReason(mod({ result: code('E_PLAN_KIND'), detail: [0x5e77, 90] }))).toBe(
    'its records of kind 90 of the service 0x5e77 have no owner: no loaded service takes that kind',
  );
  expect(moduleReason(mod({ result: code('E_PLAN_OWNER'), detail: [90, 0] }))).toBe(
    'another service already owns 0x5a',
  );
  expect(moduleReason(mod({ result: code('E_PLAN_KEY'), detail: [0x5e77, 0x1f] }))).toBe(
    'another selected module has the same key 0x1f for a kind of the service 0x5e77',
  );
  expect(moduleReason(mod({ result: code('E_MISSING') }))).toContain('a service it needs');
  expect(moduleReason(mod({ result: code('E_MISSING'), detail: [0xabcd, 0] }))).toContain('0xabcd');
  expect(moduleReason(mod({ result: code('E_CONTRACT') }))).toContain('header could not be read');
  expect(moduleReason(mod({ result: code('E_CONTRACT') }), { built: 0x000d05, device: 0x000e01 })).toBe(
    'built for runtime 0.13.5, device runs 0.14.1: repack with runtime 0.14',
  );
});

test('failures keep the loader text, a missing module names core/<module>, and active modules have no reason', () => {
  expect(moduleStateText(mod({ state: 'FAILED', result: code('E_INIT'), name: 'b.dkm' }))).toBe(
    'b not loaded: init returned non-zero',
  );
  expect(
    moduleStateText(mod({ state: 'FAILED', result: code('E_IMPORT'), needs: 'usb-bulk', name: 'usb-fast.dkm' })),
  ).toBe('usb-fast not loaded: this firmware has no core/usb-bulk. Flash firmware from the Firmware page.');
  expect(moduleStateText(mod({ state: 'SKIPPED', result: code('E_SAFE_MODE') }))).toBe(
    'm skipped: this boot is in safe mode, so no module is loaded',
  );
  expect(moduleStateText(mod({ state: 'UNLOADED', result: 0, name: 'sine.dkm' }))).toBe(
    'sine not loaded: it was unloaded while the device was running; its file is still on the card',
  );
  expect(moduleStateText(mod({ state: 'FAILED', result: code('E_RELOAD_RETAINED'), name: 'b.dkm' }))).toBe(
    'b: restart needed: a module or service could not be released; restart the device',
  );
  expect(moduleReason(mod({ state: 'ACTIVE' }))).toBeUndefined();
  expect(moduleStateText(mod({ state: 'DSP_LOADING', result: 1 }))).toBeUndefined();
  expect(moduleReason(mod({ state: 'INIT' }))).toBe('loading has not finished');
});

test('a full pool names its holders when the caller knows them', () => {
  const full = mod({ state: 'REFUSED', result: -78, detail: [1, 2] });
  const name = () => 'LFO shapes';
  expect(moduleReason(full, undefined, name, () => 'lfo_shapes_1 uses 8 shapes')).toBe(
    'no room: LFO shapes is full. lfo_shapes_1 uses 8 shapes',
  );
  expect(moduleReason(full, undefined, name)).toBe('no room: LFO shapes is full (what is short is held by its owner)');
});
