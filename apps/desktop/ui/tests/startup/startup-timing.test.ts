import { expect, it } from 'vitest';
import { startupLine } from '../../src/startup/startup-timing';

it('names the two stretches and the environment wait inside the second', () => {
  expect(startupLine({ 'dk:html': 10.4, 'dk:js': 410.2, 'dk:env': 700, 'dk:render': 910.6 })).toBe(
    'startup: html→js 400 ms, js→render 500 ms (environment 290 ms of it)',
  );
});

it('leaves the environment out when it was not marked, and says nothing without the three main marks', () => {
  expect(startupLine({ 'dk:html': 0, 'dk:js': 100, 'dk:render': 250 })).toBe(
    'startup: html→js 100 ms, js→render 150 ms',
  );
  expect(startupLine({ 'dk:html': 0, 'dk:js': 100 })).toBeUndefined();
});
