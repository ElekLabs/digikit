import { expect, test } from 'vitest';
import { explainError, symbolFileState } from '../src/settings/symbol-file-state';

const missing = '/out/dsp/review.addrmap.json: No such file or directory (os error 2)';

test('a found file is Default or Custom, with no message', () => {
  const found = symbolFileState('cf', { path: '/a', custom: false });
  expect(found.chip).toEqual({ label: 'Default', tone: 'neutral' });
  expect(found.message).toBeUndefined();
  expect(symbolFileState('sharc', { path: '/a', custom: true }).chip.label).toBe('Custom');
});

test('a missing database is a failure, a missing catalog is optional and not red', () => {
  expect(symbolFileState('cf', { path: '/a', custom: false, error: missing })).toMatchObject({
    chip: { label: 'Missing', tone: 'bad' },
    message: 'File not found.',
    optionalMissing: false,
  });
  expect(symbolFileState('catalog', { path: '/a', custom: false, error: missing })).toMatchObject({
    chip: { label: 'Optional', tone: 'muted' },
    message: 'Optional, not found.',
    detail: missing,
    optionalMissing: true,
  });
});

test('any other catalog error stays a failure', () => {
  const state = symbolFileState('catalog', {
    path: '/c/review.html',
    custom: true,
    error: 'The SHARC catalog and its sibling address map must come from the same export.',
  });
  expect(state.chip).toEqual({ label: 'Unreadable', tone: 'bad' });
  expect(state.optionalMissing).toBe(false);
});

test('an error is one short sentence: the reason when it names no path, else a plain line', () => {
  expect(explainError('/a/b.sqlite: The file is missing the SHARC symbols table', '/a/b.sqlite')).toBe(
    'The file is missing the SHARC symbols table.',
  );
  expect(explainError('/a/b.sqlite: Permission denied (os error 13)', '/a/b.sqlite')).toBe(
    'No permission to read this file.',
  );
  expect(explainError('failed at /a/b/c/d/e/f', '/a/b')).toBe('The file could not be read.');
});
