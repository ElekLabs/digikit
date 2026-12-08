// The gate runs its host chain, then the device command; fake chains see the decisions.
import { describe, expect, it } from 'vitest';
import { chainOutcome, runChain } from '../gate-chain.mjs';

const ok = { status: 0, auditFailed: false };
const bad = (status) => ({ status, auditFailed: false });

describe('runChain', () => {
  it('stops after the first failed command, on a status or on a failed audit', async () => {
    const ran = [];
    const run = (results) => (command) => (ran.push(command), results[command]);
    await runChain(['a', 'b', 'c'], run({ a: ok, b: bad(1), c: ok }));
    expect(ran).toEqual(['a', 'b']);
    ran.length = 0;
    const done = await runChain(['a', 'b'], run({ a: { status: 0, auditFailed: true }, b: ok }));
    expect(ran).toEqual(['a']);
    expect(done).toHaveLength(1);
  });
  it('runs every command when none fails', async () => {
    expect(await runChain(['a', 'b'], () => ok)).toHaveLength(2);
  });
});

describe('chainOutcome', () => {
  it('passes when both parts pass, and when there is no device part', () => {
    expect(chainOutcome({ host: [ok], device: ok })).toEqual({ code: 0, lines: [] });
    expect(chainOutcome({ host: [ok], device: undefined, hasDevice: false })).toEqual({ code: 0, lines: [] });
  });
  it('gives the host failure first and says the device part did not run', () => {
    expect(chainOutcome({ host: [bad(2)], device: undefined, hasDevice: true })).toEqual({
      code: 2,
      lines: ['gate: a host task failed', 'gate: the device part did not run because of the host failure'],
    });
  });
  it('gives a device failure or a failed read audit of a passing host', () => {
    expect(chainOutcome({ host: [ok], device: bad(4) }).code).toBe(4);
    expect(chainOutcome({ host: [ok], device: { status: 0, auditFailed: true } }).code).toBe(1);
    expect(chainOutcome({ host: [{ status: 0, auditFailed: true }], device: undefined }).code).toBe(1);
  });
});
