import { describe, expect, it } from 'vitest';
import { findingProblems } from '../../lint/test-contract.mjs';

const boot = (file) => ({
  ruleId: 'unit-tests-import-no-boot',
  file,
  text: "'@digi/test-support/device'",
  lines: "import { x } from '@digi/test-support/device';",
  message: 'boot import',
});
const was = { bootImports: ['a/old.test.ts'], helpersWithoutContract: [] };

describe('ast-grep findings judged as CI does', () => {
  it('passes a boot import the baseline lists', () => {
    expect(findingProblems([boot('a/old.test.ts')], was)).toEqual([]);
  });
  it('fails a boot import in a file the baseline does not list', () => {
    expect(findingProblems([boot('a/new.test.ts')], was)).toHaveLength(1);
  });
  it('fails a finding of a rule without a baseline', () => {
    const other = {
      ruleId: 'other-rule',
      file: 'a/old.test.ts',
      message: 'm',
      text: '',
      lines: '',
      range: { start: { line: 0 } },
    };
    expect(findingProblems([other], was)).toHaveLength(1);
  });
});
