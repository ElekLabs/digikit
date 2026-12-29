// The guard that a `dependentTasksOutputFiles` pattern of a device-test key names a file a producer declares.
import { describe, expect, it } from 'vitest';
import { overlap } from '../key-overlap.mjs';
import { outputPatternProblems } from '../output-patterns.mjs';

describe('overlap of a key pattern and an output', () => {
  it('takes `**` as zero or more segments and then requires the rest to match', () => {
    expect(overlap('**/build/*.dko.json', 'modules/a/build/x.dko.json')).toBe(true);
    expect(overlap('**/build/*.dko.json', 'dist/bytes/x.sha256')).toBe(false);
    expect(overlap('dist/**/x.key', 'dist/x.key')).toBe(true);
    expect(overlap('dist/bytes/*.key', 'dist/**/*.json')).toBe(false);
  });

  it('matches a glob of files against a glob of files', () => {
    expect(overlap('dist/ports/d1-*.dkport', 'dist/ports/*.dkport')).toBe(true);
    expect(overlap('dist/bytes/daemon-test-*.key', 'dist/bytes/images-*.sha256')).toBe(false);
  });

  it('matches two segments that both hold a `*`', () => {
    expect(overlap('dist/bytes/images-*-set-emulator.sha256', 'dist/bytes/images-dn2-set-*.sha256')).toBe(true);
    expect(overlap('dist/bytes/images-*-set-emulator.sha256', 'dist/bytes/images-dn2-roots.sha256')).toBe(false);
  });

  it('answers `below` for a pattern under an output that is a directory', () => {
    expect(overlap('dist/bytes/imges.sha256', 'dist/bytes')).toBe('below');
    expect(overlap('dist/bytes', 'dist/bytes/x.key')).toBe(false);
  });
});

const graph = (consumerTarget, outputs, tag) => {
  const nodes = {
    app: {
      name: 'app',
      data: {
        root: 'app',
        targets: {
          'test-device': { executor: 'nx:noop', dependsOn: ['test-device--x--d1'], inputs: [tag] },
          'test-device--x--d1': { executor: 'nx:run-commands', dependsOn: ['p:build'], inputs: [] },
          ...consumerTarget,
        },
      },
    },
    p: { name: 'p', data: { root: 'p', targets: { build: { outputs } } } },
  };
  return nodes;
};
const input = (pattern) => ({ dependentTasksOutputFiles: pattern, transitive: true });

describe('output patterns of a device-test key', () => {
  it('passes a pattern a declared file output matches', () => {
    expect(
      outputPatternProblems(graph({}, ['{workspaceRoot}/dist/bytes/a.sha256'], input('dist/bytes/*.sha256')), {}),
    ).toEqual([]);
  });

  it('fails a pattern under a directory output and asks for file outputs', () => {
    const problems = outputPatternProblems(
      graph({}, ['{workspaceRoot}/dist/bytes'], input('dist/bytes/imges.sha256')),
      {},
    );
    expect(problems.join()).toMatch(/declare the file outputs/);
  });

  it('fails a `**` pattern that matches nothing', () => {
    const problems = outputPatternProblems(
      graph({}, ['{workspaceRoot}/dist/bytes/a.sha256'], input('**/build/*.dko.json')),
      {},
    );
    expect(problems.join()).toMatch(/matches \*\*\/build/);
  });

  it('checks the inputs of a no-op parent', () => {
    const problems = outputPatternProblems(
      graph({}, ['{workspaceRoot}/dist/bytes/a.sha256'], input('dist/typo/*')),
      {},
    );
    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain('app:test-device:');
  });
});
