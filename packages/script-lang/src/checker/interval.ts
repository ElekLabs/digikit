/** The range a number can have, as far as the source says. `null` is a side with no known bound. */
export interface Interval {
  lo: number | null;
  hi: number | null;
}

const MIN_INT = -2147483648;
const MAX_INT = 2147483647;

export const UNKNOWN: Interval = { lo: null, hi: null };
export const interval = (lo: number, hi: number): Interval => ({ lo, hi });

/** Both sides known, and no value wraps around 32 bits. */
function exact(a: Interval, b: Interval, corner: (x: number, y: number) => number): Interval {
  if (a.lo === null || a.hi === null || b.lo === null || b.hi === null) return UNKNOWN;
  const values = [corner(a.lo, b.lo), corner(a.lo, b.hi), corner(a.hi, b.lo), corner(a.hi, b.hi)];
  const lo = Math.min(...values);
  const hi = Math.max(...values);
  return lo < MIN_INT || hi > MAX_INT ? UNKNOWN : { lo, hi };
}

/** The smaller (or larger) of the known sides; with `need` both sides must be known. */
function pick(a: number | null, b: number | null, of: (x: number, y: number) => number, need: boolean): number | null {
  if (a !== null && b !== null) return of(a, b);
  return need ? null : (a ?? b);
}

export const add = (a: Interval, b: Interval) => exact(a, b, (x, y) => x + y);
export const sub = (a: Interval, b: Interval) => exact(a, b, (x, y) => x - y);
export const mul = (a: Interval, b: Interval) => exact(a, b, (x, y) => x * y);

/** Division by a positive number; any other divisor is not followed. */
export const div = (a: Interval, b: Interval): Interval =>
  b.lo !== null && b.lo > 0 ? exact(a, b, (x, y) => Math.trunc(x / y)) : UNKNOWN;

/** The result of `%` has the sign of the dividend and is smaller than a positive divisor. */
export function mod(a: Interval, b: Interval): Interval {
  if (b.lo === null || b.lo <= 0 || b.hi === null) return UNKNOWN;
  return { lo: a.lo !== null && a.lo >= 0 ? 0 : 1 - b.hi, hi: b.hi - 1 };
}

export const negate = (a: Interval) => sub(interval(0, 0), a);
export const min = (a: Interval, b: Interval): Interval => ({
  lo: pick(a.lo, b.lo, Math.min, true),
  hi: pick(a.hi, b.hi, Math.min, false),
});
export const max = (a: Interval, b: Interval): Interval => ({
  lo: pick(a.lo, b.lo, Math.max, false),
  hi: pick(a.hi, b.hi, Math.max, true),
});
export const abs = (a: Interval): Interval =>
  a.lo === null || a.hi === null || a.lo === MIN_INT
    ? UNKNOWN
    : { lo: Math.max(0, a.lo, -a.hi), hi: Math.max(Math.abs(a.lo), Math.abs(a.hi)) };

/** Either of two values: the range that holds both. */
export const hull = (a: Interval, b: Interval): Interval => ({
  lo: pick(a.lo, b.lo, Math.min, true),
  hi: pick(a.hi, b.hi, Math.max, true),
});
