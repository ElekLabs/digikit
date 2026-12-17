// The pairs-to-invocation decision of `mise run test:fresh`: one run-many for distinct per-file targets, a split where the cross
// product would add a task, and a refusal of anything that is no device run.
import { describe, expect, it } from 'vitest';
import { freshPlan } from '../fresh-proof.mjs';

const projects = [
  { name: 'core/a', targets: ['test-device--boot--dn2', 'test-device--dn2'] },
  { name: 'core/b', targets: ['test-device--reload--dn2', 'test-device--dn2'] },
];

describe('freshPlan', () => {
  it('runs distinct targets of two projects in one call', () => {
    const { calls } = freshPlan(['core/a:test-device--boot--dn2', 'core/b:test-device--reload--dn2'], projects, 2);
    expect(calls).toHaveLength(1);
    expect(calls[0]).toContain('--parallel=2');
  });

  it('splits a generic target so the product adds no task', () => {
    const { calls } = freshPlan(['core/a:test-device--dn2', 'core/b:test-device--reload--dn2'], projects, 2);
    expect(calls).toHaveLength(2);
    expect(calls.map((c) => c.slice(0, 5).join(' '))).toContain('run-many -t test-device--dn2 -p core/a');
  });

  it('names what is no device run and plans nothing', () => {
    expect(freshPlan(['core/a:build'], projects, 2)).toEqual({ bad: ['core/a:build'], calls: [] });
  });
});
