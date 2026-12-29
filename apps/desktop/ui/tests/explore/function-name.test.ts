import { expect, it } from 'vitest';
import type { FirmwareFunctionRef } from '@digi/workbench-core/host/firmware-index.ts';
import { fullTitle, functionTitle, sourceText } from '../../src/explore/function-name';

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
    when: 'a guess from another release',
    of: {
      name: 'Mix',
      mark: 'guess' as const,
      nameSource: 'carried',
      carriedFrom: { device: 'dt2', firmware: '1.16' },
    },
    title: '~Mix',
    from: 'carried from Digitakt II OS 1.16',
  },
  { when: 'a label only', of: { label: 'envelope' }, title: '~envelope', from: undefined },
  { when: 'nothing', of: {}, title: 'FUN_1a', from: undefined },
])('names $when', ({ of, title, from }) => {
  const found = { ...unnamed, ...of };
  expect([functionTitle(found), sourceText(found)]).toEqual([title, from]);
});

it('a short name is the title, and the full one stays for the pointer', () => {
  const of = {
    entry: 16,
    name: 'dsp.stage.fn.voice_driver',
    shortName: 'voice_driver',
    label: null,
    mark: 'guess',
  } as const;
  expect(functionTitle(of)).toBe('~voice_driver');
  expect(fullTitle(of)).toBe('~dsp.stage.fn.voice_driver');
});
