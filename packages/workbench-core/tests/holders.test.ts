// Who holds a full resource: the section of `core` in a MODULES record read into sentences (src/modules/holders.ts), with a runtime that sends it and one that does not.
import { decodeModulesPage, poolHash } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { expect, test } from 'vitest';
import { heldOf, holdersOf, holdersText, type Held } from '../src/modules/holders.ts';
import { refusalReason } from '../src/transfer/refusal-text.ts';

const lfo = { owner: poolHash('lfo'), pool: poolHash('shapes') };
const send = { owner: poolHash('fx'), pool: poolHash('send_slots') };
const core = poolHash('core').toString(16).padStart(8, '0');

const module = (name: string, claims: [{ owner: number; pool: number }, number, number][]) => ({
  name,
  sections: claims.length
    ? { [core]: claims.flatMap(([of, place, units]) => [of.owner, of.pool, place * 0x10000 + units]) }
    : {},
});

test('the claims of a record are read, and a runtime that sends none says nothing', () => {
  const held = heldOf([module('lfo_shapes_1', [[lfo, 0, 8]]), module('echo', [[send, 2, 1]])]);
  expect(holdersOf(held, send.owner, send.pool)).toEqual([{ module: 'echo', units: 1, places: [2] }]);
  expect(holdersText(held, lfo.owner, lfo.pool)).toBe('lfo_shapes_1 uses 8 shapes');
  expect(holdersText(held, send.owner, send.pool)).toBe('echo uses 1 effect (place 2)');
  expect(holdersText(heldOf([module('lfo_shapes_1', [])]), lfo.owner, lfo.pool)).toBeUndefined();
});

/** A MODULES page of one record `name` whose sections are `words` under the core's name, or none. */
function page(name: string, words: number[]): Uint8Array {
  const sections = words.length ? 5 + 4 * words.length : 0;
  const b = new Uint8Array(18 + 61 + 1 + sections);
  const v = new DataView(b.buffer);
  b[16] = b[17] = 1;
  b.set(new TextEncoder().encode(name), 19);
  b[18 + 61] = words.length ? 1 : 0;
  if (words.length) {
    v.setUint32(80, poolHash('core'));
    b[84] = words.length;
    words.forEach((w, i) => v.setUint32(85 + 4 * i, w));
  }
  return b;
}

test('the section of a reply leaves the record as a workbench without it reads it, and a reply without it holds nothing', () => {
  const caps = (1 << CAP.MODULES) | (1 << CAP.MODULE_SECTIONS);
  const [sent] = decodeModulesPage(page('lfo_shapes_1', [lfo.owner, lfo.pool, 8]), caps).modules;
  const [old] = decodeModulesPage(page('lfo_shapes_1', []), caps).modules;
  expect({ ...sent!, sections: {} }).toEqual(old);
  expect(holdersText(heldOf([sent!]), lfo.owner, lfo.pool)).toBe('lfo_shapes_1 uses 8 shapes');
  expect(holdersText(heldOf([old!]), lfo.owner, lfo.pool)).toBeUndefined();
});

test('the largest share leads', () => {
  const held: Held[] = heldOf([module('a', [[lfo, 0, 2]]), module('b', [[lfo, 0, 6]])]);
  expect(holdersText(held, lfo.owner, lfo.pool)).toBe('b uses 6 shapes, a uses 2 shapes');
});

test('a refused load names who holds the pool when the device said so', () => {
  const word = (5 << 24) | (3 << 16) | (lfo.pool & 0xffff);
  const held = heldOf([module('lfo_shapes_1', [[lfo, 0, 8]])]);
  expect(refusalReason(word, 'modules/b.dkm', { services: [], held })).toBe(
    'Not enough shapes for b: LFO shapes is full: lfo_shapes_1 uses 8 shapes. Unload a module that uses it.',
  );
  expect(refusalReason(word, 'modules/b.dkm', { services: [] })).toBe(
    'Not enough shapes for b: lfo.shapes (LFO shapes) is short. Unload a module that uses it.',
  );
});
