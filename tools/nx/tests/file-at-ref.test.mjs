// The gate reads the base copy of a committed object through git: a path that is not at the ref reads as absent, any other git failure is an error.
import { describe, expect, it } from 'vitest';
import { fileAtRef } from '../file-at-ref.mjs';

const at = (done) => fileAtRef('/repo', 'HEAD', 'a.json', () => done);

describe('fileAtRef', () => {
  it('is the text git printed on success', () => {
    expect(at({ status: 0, stdout: 'text', stderr: '' })).toBe('text');
  });

  it('is undefined for a path that is not at the ref, whichever way git says it', () => {
    expect(
      at({ status: 128, stdout: '', stderr: "fatal: path 'a.json' exists on disk, but not in 'HEAD'" }),
    ).toBeUndefined();
    expect(at({ status: 128, stdout: '', stderr: "fatal: path 'a.json' does not exist in 'HEAD'" })).toBeUndefined();
  });

  it('throws with the reason on any other git failure, and when git did not run', () => {
    expect(() => at({ status: 128, stdout: '', stderr: 'fatal: invalid object name no-such-ref.\n' })).toThrow(
      /invalid object name no-such-ref/,
    );
    expect(() => at({ status: null, error: new Error('ENOENT'), stderr: "does not exist in 'HEAD'" })).toThrow(
      /ENOENT/,
    );
  });
});
