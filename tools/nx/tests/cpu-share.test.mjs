// The job share of a heavy run (tools/nx/resources.mjs jobShare).
import { describe, expect, it } from 'vitest';
import { PROTOCOL_VERSION, selectAdmission } from '../../devtools/emu-slot.mjs';
import {
  BUILD_NICE,
  EMULATOR_CORES_LIMIT,
  LAUNCHER_NICE,
  compileJobs,
  emulatorBudget,
  heavyJobShare,
  jobShare,
  niceCommand,
} from '../resources.mjs';

describe('niceCommand', () => {
  const cargo = ['cargo', 'build'];
  it('adds only what is missing from the current niceness', () => {
    expect(niceCommand(LAUNCHER_NICE, cargo, 'linux', () => 0)).toEqual(['nice', '-n', '10', ...cargo]);
    expect(niceCommand(BUILD_NICE, cargo, 'linux', () => 0)).toEqual(['nice', '-n', '20', ...cargo]);
    expect(niceCommand(BUILD_NICE, cargo, 'linux', () => 10)).toEqual(['nice', '-n', '10', ...cargo]);
  });
  it('leaves the command unchanged when nothing is missing, and on win32', () => {
    expect(niceCommand(LAUNCHER_NICE, cargo, 'linux', () => 10)).toEqual(cargo);
    expect(niceCommand(LAUNCHER_NICE, cargo, 'linux', () => 20)).toEqual(cargo);
    expect(niceCommand(BUILD_NICE, cargo, 'linux', () => 20)).toEqual(cargo);
    expect(niceCommand(BUILD_NICE, cargo, 'win32', () => 0)).toEqual(cargo);
  });
});

describe('emulatorBudget', () => {
  it('is the smaller of the machine budget and the limit', () => {
    expect(emulatorBudget(4).budget).toBe(4);
    expect(emulatorBudget(12).budget).toBe(EMULATOR_CORES_LIMIT);
    expect(emulatorBudget(12).tasks).toBeLessThanOrEqual(EMULATOR_CORES_LIMIT);
  });
  it('lets an explicit DIGI_BUDGET win', () => {
    expect(emulatorBudget(12, '16').budget).toBe(16);
    expect(emulatorBudget(12, '3').budget).toBe(3);
  });
  it('admits eight one-core tasks and refuses a ninth', () => {
    const { budget: cores } = emulatorBudget(12);
    const one = { cores: 1, name: 'x', protocol: PROTOCOL_VERSION, overtaken: 0 };
    const decide = (inUse) => selectAdmission({ waiters: [one], me: 'x', used: inUse, inUse, capacity: cores });
    expect(decide(7).admit).toBe(true);
    expect(decide(8).admit).toBe(false);
  });
});

describe('heavyJobShare', () => {
  it('divides the budget by the heavy-run slots', () => {
    expect(heavyJobShare(12, {})).toBe(4);
    expect(heavyJobShare(12, { DIGI_HEAVY_SLOTS: '2' })).toBe(6);
  });
  it('keeps a floor of two and never exceeds the budget', () => {
    expect(heavyJobShare(4, { DIGI_HEAVY_SLOTS: '9' })).toBe(2);
    expect(heavyJobShare(1, {})).toBe(1);
    expect(heavyJobShare(12, { DIGI_HEAVY_SLOTS: '1' })).toBe(12);
  });
});

describe('jobShare', () => {
  it('gives an idle machine the whole budget and divides it among holders', () => {
    expect(jobShare(12, 0)).toBe(12);
    expect(jobShare(12, 1)).toBe(6);
    expect(jobShare(12, 3)).toBe(3);
  });
  it('keeps a floor of two and never exceeds the budget', () => {
    expect(jobShare(12, 9)).toBe(2);
    expect(jobShare(4, 3)).toBe(2);
    expect(jobShare(2, 5)).toBe(2);
    expect(jobShare(1, 0)).toBe(1);
  });
  it('counts a run inside a holder as one of the holders', () => {
    expect(jobShare(12, 1, true)).toBe(12);
    expect(jobShare(12, 3, true)).toBe(4);
  });
});

describe('compileJobs', () => {
  it('takes a slot share of the cores, and DIGI_JOBS when set', () => {
    expect(compileJobs(16, {})).toBe(4);
    expect(compileJobs(2, {})).toBe(1);
    expect(compileJobs(16, { DIGI_JOBS: '9' })).toBe(9);
    expect(compileJobs(16, { DIGI_JOBS: '0' })).toBe(4);
    expect(compileJobs(16, { DIGI_JOBS: 'x', DIGI_BENCH_SLOTS: '2' })).toBe(8);
  });
});
