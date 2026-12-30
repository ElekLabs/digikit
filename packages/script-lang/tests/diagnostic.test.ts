import { describe, expect, it } from 'vitest';
import { diagnosticAt } from '../src/diagnostic.ts';

describe('diagnosticAt', () => {
  it.each([
    [0, 1, 1],
    [2, 1, 3],
    [3, 2, 1],
    [8, 3, 1],
  ])('names offset %i as line %i, column %i', (start, line, column) => {
    expect(diagnosticAt('ab\ncdef\ngh', 'error', 'type', '', { start, end: start })).toMatchObject({ line, column });
  });
});
