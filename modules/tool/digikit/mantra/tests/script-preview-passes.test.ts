import { describe, expect, it } from 'vitest';
import { passUpTo, type RunPass } from '../workbench/script-editor/preview-passes';
import { shownSteps, stepState } from '../workbench/script-editor/shown-steps';

const inputs = { length: 4, trigs: [true, false, false, false, true], params: [7] };

describe('the passes', () => {
  it('runs from the first pass, each with the list of the one before', () => {
    const seen: unknown[] = [];
    const run: RunPass = (given) => {
      seen.push(given);
      return { steps: ['x...', '.x..', '..x.'][given.pass]! };
    };
    const { number, pass, failure } = passUpTo(run, inputs, 2);
    // the trigs past the length are not part of the track
    const common = { length: 4, params: [7], trigs: 'x...' };
    expect(seen).toEqual([
      { ...common, pass: 0, previous: '' },
      { ...common, pass: 1, previous: 'x...' },
      { ...common, pass: 2, previous: '.x..' },
    ]);
    expect([number, pass!.mask[0], failure]).toEqual([2, 4, undefined]);
  });

  it('gives the pass before one that fails and says which failed and why', () => {
    const run: RunPass = ({ pass }) => (pass === 1 ? { error: 'divide-by-zero' } : { steps: 'xxxx' });
    const made = passUpTo(run, inputs, 3);
    expect(made.number).toBe(0);
    expect(made.pass!.steps).toBe('xxxx');
    expect(made.failure).toBe('Pass 2 stopped: the script divided by 0.');
  });
});

it('shows a pass as it was made and marks the trigs that changed since', () => {
  const { pass } = passUpTo(() => ({ steps: 'x.x.' }), { ...inputs, trigs: [true, true, false, false] }, 0);
  expect(shownSteps(pass, 2, [false, true, true, false])).toEqual([
    { state: 'plays', trig: false, changed: true },
    { state: 'rests', trig: true, changed: false },
    { state: 'empty', trig: true, changed: true },
    { state: 'empty', trig: false, changed: false },
  ]);
});

it.each([
  [true, true, 'plays'],
  [true, false, 'rests'],
  [false, true, 'empty'],
  [false, false, 'empty'],
] as const)('gives a step with trig %s that is picked %s the state %s', (trig, picked, state) => {
  expect(stepState(trig, picked)).toBe(state);
});
