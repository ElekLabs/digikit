import { describe, expect, it } from 'vitest';
import { caseProblems, ratchetProblems, ruleChanges, writeRefusals } from '../../lint/arch-rules.mjs';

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
    const changes = ruleChanges(['rule-x', 'rule-y', 'rule-new'], ['rule-x', 'rule-y']);
    expect(writeRefusals(found, was, changes)).toEqual(['rule-x']);
    expect(ratchetProblems(found, found, was, changes)).toEqual([expect.stringMatching(/^rule-x: /)]);
  });
  it('keeps the old total for a renamed rule, so it cannot bring more cases', () => {
    const changes = ruleChanges(['rule-z', 'rule-y'], ['rule-x', 'rule-y'], new Map([['rule-z', 'rule-x']]));
    const moved = { 'a/big.rs: rule-z': 3, 'b/old.rs: rule-y': 1 };
    expect(ratchetProblems(moved, moved, was, changes)).toEqual([]);
    const more = { ...moved, 'c/new.rs: rule-z': 1 };
    expect(ratchetProblems(more, more, was, changes)).toEqual([expect.stringContaining('in its own PR')]);
    expect(writeRefusals(more, was, changes)).toEqual([expect.stringMatching(/^rule-z: /)]);
  });
  it('lets no new rule bring cases when a rule has gone', () => {
    const changes = ruleChanges(['rule-z', 'rule-y'], ['rule-x', 'rule-y']);
    const found = { 'a/big.rs: rule-z': 1, 'b/old.rs: rule-y': 1 };
    expect(writeRefusals(found, was, changes)).toEqual([expect.stringMatching(/^rule-z: .*in its own PR/)]);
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

  it("names each new case and the rule's own message and note", () => {
    const cases = [{ key: 'a/new.h: rule-x', line: 3, message: 'Move it to the package.', note: 'See the design.' }];
    const [problem] = caseProblems(cases, {}, ['a/new.h']);
    expect(problem).toContain('a/new.h:3');
    expect(problem).toContain('Move it to the package.');
    expect(problem).toContain('See the design.');
  });
});
