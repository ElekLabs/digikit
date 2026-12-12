import { expect } from 'vitest';

/** The pass check of a recorded report. */
export function expectSafetyReport(report: { pass: boolean }) {
  expect(report.pass, 'every emulator and exported overlay meets the write-safety policy').toBe(true);
}
