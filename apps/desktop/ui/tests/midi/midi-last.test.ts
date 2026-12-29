// What the panel says of the last message (apps/desktop/ui/src/midi/midi-last.ts).
import { expect, test } from 'vitest';
import { createLastReader } from '../../src/midi/midi-last';

test('an NRPN is read per channel; notes, a zero velocity and an RPN are told apart', () => {
  const reader = createLastReader();
  const read = (...bytes: number[]) => reader.read(Uint8Array.from(bytes));
  expect(read(0xb0, 99, 1)).toMatchObject({ kind: 'CC', number: '99' });
  read(0xb0, 98, 20);
  // another channel's data entry has no parameter selected
  expect(read(0xb1, 6, 3)).toMatchObject({ kind: 'CC', channel: 2 });
  expect(read(0xb0, 6, 64)).toEqual({ kind: 'NRPN', number: '1:20', value: 8192, channel: 1 });
  expect(read(0xb0, 38, 5)).toEqual({ kind: 'NRPN', number: '1:20', value: 8197, channel: 1 });
  read(0xb0, 101, 0);
  expect(read(0xb0, 6, 1)).toMatchObject({ kind: 'CC', number: '6' });
  expect(read(0x92, 60, 100)).toEqual({ kind: 'Note On', number: '60 (C4)', value: 100, channel: 3 });
  expect(read(0x92, 60, 0)).toMatchObject({ kind: 'Note Off' });
  expect(read(0xfa)).toEqual({ kind: 'Start', number: '' });
});
