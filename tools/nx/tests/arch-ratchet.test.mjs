import { describe, expect, it } from 'vitest';
import { caseProblems, ratchetProblems, writeRefusals } from '../../lint/arch-rules.mjs';

const was = { 'a/big.rs: rule-x': 3, 'b/old.rs: rule-y': 1 };

describe('the architecture ratchet decides per rule', () => {
  it('passes a split that moves cases into new files with the same total', () => {
    const found = {
      'a/big.rs: rule-x': 1,
      'a/big/one.rs: rule-x': 1,
      'a/big/two.rs: rule-x': 1,
      'b/old.rs: rule-y': 1,
    };
    expect(ratchetProblems(found, found, was)).toEqual([]);
    expect(writeRefusals(found, was)).toEqual([]);
  });
  it('fails a new case that raises the total of a rule', () => {
    const found = { ...was, 'c/new.rs: rule-x': 1 };
    expect(ratchetProblems(found, was, was)).toHaveLength(1);
    expect(writeRefusals(found, was)).toEqual(['rule-x']);
  });
  it('fails a baseline that holds more than the merge-base', () => {
    const grown = { ...was, 'c/new.rs: rule-x': 1 };
    expect(ratchetProblems(grown, grown, was)).toHaveLength(1);
  });
  it('lets a rule that is new since the merge-base record its cases, and no other rule grow', () => {
    const found = { ...was, 'c/new.rs: rule-new': 2, 'c/new.rs: rule-x': 1 };
    const introduced = (rule) => rule === 'rule-new';
    expect(writeRefusals(found, was, introduced)).toEqual(['rule-x']);
    expect(ratchetProblems(found, found, was, introduced)).toEqual([expect.stringMatching(/^rule-x: /)]);
  });
  it('asks to shrink when a total fell', () => {
    expect(ratchetProblems({ 'a/big.rs: rule-x': 2, 'b/old.rs: rule-y': 1 }, was, was)).toHaveLength(1);
  });
  it('judges the staged files of a split by their sum', () => {
    const cases = [
      { key: 'a/big.rs: rule-x', line: 1, message: '' },
      { key: 'a/big/one.rs: rule-x', line: 1, message: '' },
    ];
    expect(caseProblems(cases, was, ['a/big.rs', 'a/big/one.rs'])).toEqual([]);
  });
});
