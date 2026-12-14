// The underrun rate of the status bar (apps/desktop/ui/src/profile/underrun-rate.ts).
import { expect, test } from 'vitest';
import {
  UNDERRUN_WINDOW_S,
  formatUnderrunRate,
  underrunRate,
  type UnderrunReading,
} from '../../src/profile/underrun-rate.ts';

/** The shell's use: one reading per poll. */
function feed(readings: UnderrunReading[]) {
  let history: UnderrunReading[] = [];
  let rate: number | undefined;
  for (const reading of readings) ({ history, perMinute: rate } = underrunRate(history, reading));
  return { history, rate };
}

test('the first reading has no rate; the next ones give the growth per minute', () => {
  expect(feed([{ events: 5, wall: 100 }]).rate).toBeUndefined();
  expect(
    feed([
      { events: 5, wall: 100 },
      { events: 5, wall: 130 },
    ]).rate,
  ).toBe(0);
  expect(
    feed([
      { events: 5, wall: 100 },
      { events: 8, wall: 130 },
    ]).rate,
  ).toBe(6);
});

test('only the last minute counts: an old burst is forgotten', () => {
  const readings: UnderrunReading[] = [];
  for (let t = 0; t <= 3 * UNDERRUN_WINDOW_S; t += 5) readings.push({ events: t < 20 ? t : 20, wall: 10 + t });
  const { history, rate } = feed(readings);
  expect(rate).toBe(0);
  expect(history[history.length - 1]!.wall - history[0]!.wall).toBeLessThan(UNDERRUN_WINDOW_S + 5);
});

test('a counter or clock that goes back (a new session) starts again; no audio status drops the readings', () => {
  const afterRestart = feed([
    { events: 50, wall: 400 },
    { events: 60, wall: 410 },
    { events: 1, wall: 3 },
  ]);
  expect(afterRestart).toEqual({ history: [{ events: 1, wall: 3 }], rate: undefined });
  expect(underrunRate([{ events: 1, wall: 3 }], undefined)).toEqual({ history: [], perMinute: undefined });
});

test('the words keep one decimal under ten and are singular for one', () => {
  expect(formatUnderrunRate(0)).toBe('0 underruns/min');
  expect(formatUnderrunRate(1)).toBe('1 underrun/min');
  expect(formatUnderrunRate(0.46)).toBe('0.5 underruns/min');
  expect(formatUnderrunRate(3)).toBe('3 underruns/min');
  expect(formatUnderrunRate(12.6)).toBe('13 underruns/min');
});
