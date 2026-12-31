// The result of a DSP baseline as the views read it (`dk.dsp-baseline/1`, packages/dsp-quality/src/result), and what they
// derive from it. A view needs no knowledge of the baseline: every outcome names its check, expectation and limit.

export type Status = 'pass' | 'fail' | 'notJudged' | 'notRun' | 'stepped' | 'pitch' | 'exempt' | 'notDeclared' | 'info';
export type LevelName = 'Safe' | 'Clean' | 'Smooth' | 'Specified';

export interface LevelVerdict {
  level: LevelName;
  status: Status;
  failures: number;
  passed: number;
  notJudged: number;
  provisional: boolean;
}

export interface Outcome {
  test: string;
  check: string;
  knob: string | null;
  expectation: string | null;
  level: LevelName | null;
  status: Status;
  value: string;
  limit: string | null;
  over: number;
  detail: string;
  plot: string | null;
  provisional: boolean;
  noReference: boolean;
}

export interface Plot {
  seconds: number;
  knob: number[] | null;
  output: { lo: number[]; hi: number[] };
  levels: { label: string; db: number[]; limitDb: number } | null;
  marks: [number, number][];
  excerpt: [number, number];
  players: Sound[];
}

/** One sound of a failure, as data. */
export interface Sound {
  label: string;
  /** What was done to it, such as a gain. */
  note?: string;
  src: string;
}

/** One case of a module's own test file. It belongs to no level. */
export interface TestResult {
  test: string;
  name: string;
  device: string;
  status: 'pass' | 'fail' | 'notJudged' | 'notRun';
  /** Why it failed or was not judged. */
  notes: string[];
}

export interface Report {
  module: string;
  name: string;
  version: string;
  digest: string;
  dateMs: number;
  quick: boolean;
  path: string;
  devices: string[];
  seconds: number;
  expectations: { expectations: { id: string; check?: string; provisional?: boolean }[] };
  outcomes: Outcome[];
  verdict: { levels: LevelVerdict[]; reached: LevelName | null };
  reference: Partial<Record<string, number | null>>;
  plots: Record<string, Plot>;
  notRun: string[];
  /** Absent in a result made before module tests. */
  tests?: TestResult[];
}

export interface ReportSet {
  schema: string;
  reports: Report[];
}

export const SCHEMA = 'dk.dsp-baseline/1';

/** The symbol and word of a status: colour alone never says it. */
export const statusMark: Record<Status, { symbol: string; word: string }> = {
  pass: { symbol: '✓', word: 'Pass' },
  fail: { symbol: '✕', word: 'Fail' },
  notJudged: { symbol: '?', word: 'Not judged' },
  notRun: { symbol: '–', word: 'Not run' },
  stepped: { symbol: '–', word: 'Stepped' },
  pitch: { symbol: '–', word: 'Pitch knob' },
  exempt: { symbol: '–', word: 'Exempt' },
  notDeclared: { symbol: '○', word: 'Not declared' },
  info: { symbol: '·', word: 'Value' },
};

/** The outcomes that failed, in the order of the result: lowest level first, then furthest past the limit. */
export const failures = (report: Report) => report.outcomes.filter((outcome) => outcome.status === 'fail');

/** The judged outcomes of no knob that did not fail. */
export const otherChecks = (report: Report) =>
  report.outcomes.filter((outcome) => !outcome.knob && outcome.level !== null && outcome.status !== 'fail');

/** The outcomes of no knob that are only numbers. */
export const measuredValues = (report: Report) =>
  report.outcomes.filter((outcome) => !outcome.knob && outcome.status === 'info');

/** "limit -30 dB, provisional, no Elektron reference": what a failure is judged against. */
export const limitText = (outcome: Outcome) =>
  [
    `limit ${outcome.limit}`,
    outcome.provisional ? 'provisional' : '',
    outcome.noReference ? 'no Elektron reference' : '',
  ]
    .filter(Boolean)
    .join(', ');

/** The knobs and checks of the outcomes that are of a knob, and the outcome of each pair. */
export function matrix(report: Report) {
  const knobs: string[] = [];
  const cells = new Map<string, Outcome>();
  for (const outcome of report.outcomes) {
    if (!outcome.knob || !outcome.expectation) continue;
    if (!knobs.includes(outcome.knob)) knobs.push(outcome.knob);
    cells.set(`${outcome.knob}\n${outcome.expectation}`, outcome);
  }
  const used = new Set([...cells.values()].map((outcome) => outcome.expectation));
  const columns = report.expectations.expectations.filter((expected) => used.has(expected.id));
  return {
    knobs: knobs.toSorted(),
    columns,
    cell: (knob: string, expectation: string) => cells.get(`${knob}\n${expectation}`),
  };
}

export const overText = (outcome: Outcome) =>
  `+${outcome.over < 10 ? outcome.over.toFixed(1) : Math.round(outcome.over)}${outcome.limit?.includes('dB') ? ' dB' : ''}`;

/** "Version 0.1.1 · 30 Dec 2026, 20:00 · Digitone II": which run a result is of. */
export const metaText = (report: Report, deviceName: (id: string) => string) =>
  [
    report.version ? `Version ${report.version}` : '',
    new Date(report.dateMs).toLocaleString('en-GB', {
      day: 'numeric',
      month: 'short',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    }),
    report.devices.map(deviceName).join(', '),
    report.quick ? '' : 'Full run',
  ]
    .filter(Boolean)
    .join(' · ');

/** The cases of one test on one device: how many passed, and a row for each thing to read. */
export interface TestFile {
  test: string;
  device: string;
  passed: number;
  /** The cases that did not pass, and the passed cases with a check that was not run. */
  others: TestResult[];
}

/** The cases by test and device, in the order of the result. */
export function testFiles(tests: TestResult[]): TestFile[] {
  const files = new Map<string, TestFile>();
  for (const result of tests) {
    const key = `${result.test}\n${result.device}`;
    const file = files.get(key) ?? { test: result.test, device: result.device, passed: 0, others: [] };
    files.set(key, file);
    if (result.status !== 'pass') file.others.push(result);
    else {
      file.passed++;
      // the case passed, and its notes say which of its checks did not run
      if (result.notes.length) file.others.push({ ...result, status: 'notRun' });
    }
  }
  return [...files.values()];
}
