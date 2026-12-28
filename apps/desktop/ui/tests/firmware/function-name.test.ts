import { expect, it } from 'vitest';
import type { FirmwareFunctionRef } from '@digi/workbench-core/host/firmware-index.ts';
import { functionTitle, sourceText } from '../../src/firmware/explore/function-name';

const unnamed: FirmwareFunctionRef = {
  cpu: 'sharc',
  entry: 0x1a,
  name: null,
  label: null,
  nameSource: null,
  mark: null,
  carriedFrom: null,
};

it.each([
  { when: 'a sure name', of: { name: 'Mix', mark: 'sure' as const, nameSource: 'note' }, title: 'Mix', from: 'note' },
  {
    when: 'a guess from another device',
    of: { name: 'Mix', mark: 'guess' as const, nameSource: 'carried', carriedFrom: 'dn2' },
    title: '~Mix',
    from: 'carried from Digitone II',
  },
  { when: 'a label only', of: { label: 'envelope' }, title: '~envelope', from: undefined },
  { when: 'nothing', of: {}, title: 'FUN_1a', from: undefined },
])('names $when', ({ of, title, from }) => {
  const found = { ...unnamed, ...of };
  expect([functionTitle(found), sourceText(found)]).toEqual([title, from]);
});
