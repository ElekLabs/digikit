// The decision of the outputs-under-out/ rule of check-keys.
import { describe, expect, it } from 'vitest';
import { outOutputProblems } from '../out-outputs.mjs';

const node = (name, targets) => ({ name, data: { targets } });

describe('outputs under out/', () => {
  it('names a target that declares an output under out/', () => {
    const nodes = { docs: node('docs', { build: { outputs: ['{workspaceRoot}/out/x', '{workspaceRoot}/dist/y'] } }) };
    expect(outOutputProblems(nodes)).toEqual([
      expect.stringContaining('docs:build declares the output {workspaceRoot}/out/x'),
    ]);
  });

  it('accepts dist/, other roots and targets without outputs', () => {
    const nodes = {
      a: node('a', {
        t: { outputs: ['{workspaceRoot}/dist/x', '{projectRoot}/build', '{workspaceRoot}/outer/x'] },
        u: {},
      }),
    };
    expect(outOutputProblems(nodes)).toEqual([]);
  });
});
