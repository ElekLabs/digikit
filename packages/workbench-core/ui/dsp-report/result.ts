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
  players: { label: string; src: string }[];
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
