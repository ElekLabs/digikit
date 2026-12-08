import { expect, test } from 'vitest';
import { targetChoices, targetFromValue, targetValue } from '../src/transfer/target-choices.ts';

test('the port of the current target stays listed after it is unplugged', () => {
  const choices = targetChoices({ emulator: true, ports: ['Port A'], current: { kind: 'midi', port: 'Port B' } });
  expect(choices.ports).toEqual(['Port B', 'Port A']);
  expect(choices.labels['Port B']).toContain('Port B');
});

test('a listed current port is not repeated, and a non-MIDI target adds none', () => {
  expect(targetChoices({ emulator: true, ports: ['Port A'], current: { kind: 'midi', port: 'Port A' } }).ports).toEqual(
    ['Port A'],
  );
  expect(targetChoices({ emulator: true, ports: ['Port A'], current: { kind: 'emulator' } }).ports).toEqual(['Port A']);
});

test('the emulator is offered only where the app has one', () => {
  expect(targetChoices({ emulator: false, ports: [], current: { kind: 'none' } }).emulator).toBe(false);
  expect(targetChoices({ emulator: true, ports: [], current: { kind: 'none' } }).emulator).toBe(true);
});

test('a target and its select value convert both ways', () => {
  for (const t of [{ kind: 'emulator' }, { kind: 'none' }, { kind: 'midi', port: 'Port A' }] as const)
    expect(targetFromValue(targetValue(t))).toEqual(t);
});
