import { eventText, runtimeEvent } from '@digi/dk-session';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import { expect, test } from 'vitest';

const event = (kind: number, args: number[]) => runtimeEvent({ seq: 1, time: 0, kind, flags: 0, args });

test('a PEER_STAGE event names its step and shows the detail word in hex', () => {
  const e = event(LOG_KIND.PEER_STAGE, [2, 3, 0x44202800, 0, 0]);
  expect(e.kind).toBe('PEER_STAGE');
  expect(e.fields).toEqual({ generation: 2, step: 'cleared', detail: '44202800' });
});

test('the program counter of step 1 is named in the peer address space, no other step is', () => {
  const asked: [string, number][] = [];
  const resolve = (cpu: 'cf' | 'sharc' | 'peer', addr: number) => {
    asked.push([cpu, addr]);
    return 'peer.stock+0x10';
  };
  expect(eventText(event(LOG_KIND.PEER_STAGE, [1, 1, 0x40009000, 0, 0]), new Map(), resolve)).toContain(
    'detail=40009000 (peer.stock+0x10)',
  );
  eventText(event(LOG_KIND.PEER_STAGE, [1, 4, 0x48000000, 0, 0]), new Map(), resolve);
  expect(asked).toEqual([['peer', 0x40009000]]);
});

test('a PEER_EVENT event names its code', () => {
  expect(event(LOG_KIND.PEER_EVENT, [1, 1, 3, 5, 1]).fields).toEqual({
    generation: 1,
    code: 'guard',
    a: 3,
    b: 5,
    c: 1,
  });
});
