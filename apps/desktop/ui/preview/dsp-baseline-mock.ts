// Made-up baseline results for the preview. `?dspresult=<url>` shows a real result file instead; `?dsprun=hold` keeps a
// run going.
import type { Report, ReportSet } from '@digi/workbench-core/ui/dsp-report/result.ts';

const query = () => new URLSearchParams(location.search);

const wave = (n: number, at: (t: number) => number) => Array.from({ length: n }, (_, i) => at(i / (n - 1)));

function madeUp(): Report {
  const amplitude = wave(600, (t) => (0.25 + 0.35 * t) * Math.abs(Math.sin(t * 480)));
  const inside = (t: number) => t > 0.46 && t < 0.68;
  const outcome = (
    check: string,
    knob: string | null,
    status: Report['outcomes'][number]['status'],
    value: string,
    extra: Partial<Report['outcomes'][number]> = {},
  ): Report['outcomes'][number] => ({
    test: knob ? 'knob-movement' : 'module-check',
    check,
    knob,
    expectation: check.toLowerCase(),
    level: check === 'Click' || check === 'Zipper' ? 'Smooth' : 'Clean',
    status,
    value,
    limit: { Click: '-30 dB', Zipper: '-60 dB', Dropout: '-20 dB' }[check] ?? '0 samples',
    over: 0,
    detail: 'dn2, sine 220 Hz -12 dBFS, slow sweep',
    plot: null,
    provisional: check === 'Click' || check === 'Zipper',
    noReference: false,
    ...extra,
  });
  return {
    module: 'acme/send-effect',
    name: 'Send Effect',
    version: '0.2.0',
    digest: 'made-up',
    dateMs: Date.UTC(2026, 11, 30, 9, 0),
    quick: true,
    path: 'device path',
    devices: ['dn2'],
    seconds: 41,
    expectations: {
      expectations: [
        { id: 'dropout', check: 'Dropout' },
        { id: 'click', check: 'Click', provisional: true },
        { id: 'zipper', check: 'Zipper', provisional: true },
      ],
    },
    outcomes: [
      outcome('Click', 'MIX (runtime)', 'fail', '8 dB', { over: 38, plot: 'plot-0' }),
      outcome('Zipper', 'RATE', 'fail', '-48 dB', { over: 12, plot: 'plot-0' }),
      outcome('Dropout', 'RATE', 'pass', '-2 dB'),
      outcome('Dropout', 'DEPTH', 'pass', '-1 dB'),
      outcome('Dropout', 'MIX (runtime)', 'pass', '-3 dB'),
      outcome('Click', 'RATE', 'pass', '-61 dB'),
      outcome('Click', 'DEPTH', 'pass', '-78 dB'),
      outcome('Zipper', 'DEPTH', 'pass', '-80 dB'),
      outcome('Zipper', 'MIX (runtime)', 'pass', '-71 dB'),
      outcome('Dropout', 'MODE', 'pass', '-4 dB'),
      outcome('Click', 'MODE', 'notJudged', 'the sound hides it'),
      outcome('Zipper', 'MODE', 'stepped', 'stepped'),
      outcome('Clipping', null, 'pass', '0 samples'),
      outcome('DC', null, 'pass', '-90 dBFS', { limit: '-50 dBFS' }),
      outcome('Hook health', null, 'pass', '12 cases', { level: 'Safe', limit: '0 failed cases' }),
    ],
    verdict: {
      levels: [
        { level: 'Safe', status: 'pass', failures: 0, passed: 3, notJudged: 0, provisional: false },
        { level: 'Clean', status: 'pass', failures: 0, passed: 6, notJudged: 0, provisional: false },
        { level: 'Smooth', status: 'fail', failures: 2, passed: 5, notJudged: 1, provisional: true },
        { level: 'Specified', status: 'notDeclared', failures: 0, passed: 0, notJudged: 0, provisional: false },
      ],
      reached: 'Clean',
    },
    reference: { click: -40, zipper: -75 },
    plots: {
      'plot-0': {
        seconds: 6,
        knob: wave(600, (t) => Math.min(1, Math.max(0, (t - 0.1) / 0.75))),
        output: { lo: amplitude.map((v) => -v), hi: amplitude },
        levels: {
          label: 'Residual',
          db: wave(600, (t) => (inside(t) ? -12 + 16 * Math.abs(Math.sin(t * 900)) : -74 + 6 * Math.sin(t * 1300))),
          limitDb: -30,
        },
        marks: [[2.76, 4.08]],
        excerpt: [3, 3.6],
        players: [
          { label: 'Source', src: 'data:audio/wav;base64,' },
          { label: 'Output', src: 'data:audio/wav;base64,' },
          { label: 'Residual', note: '+20 dB', src: 'data:audio/wav;base64,' },
        ],
      },
    },
    notRun: [],
    tests: [
      { test: 'Shift', name: 'a tone moves up by the shift', device: 'dn2', status: 'pass', notes: [] },
      {
        test: 'Shift',
        name: 'move RATE',
        device: 'dn2',
        status: 'fail',
        notes: ['Click: -12 dB, limit -30 dB  [RATE]  (dn2, chord, jump)'],
      },
      {
        test: 'Shift',
        name: 'move DEPTH',
        device: 'dn2',
        status: 'notJudged',
        notes: ['Click: the sound hides it  [DEPTH]  (dn2, chord, jump)'],
      },
    ],
  };
}

async function file(): Promise<string> {
  const url = query().get('dspresult');
  if (url) return (await fetch(url)).text();
  return JSON.stringify({ schema: 'dk.dsp-baseline/1', reports: [madeUp()] } satisfies ReportSet);
}

export const dspBaseline = {
  modules: () => {
    const listed = query().get('dspmodules');
    return listed ? listed.split(',').map((id) => ({ id, name: id.split('/')[1]! })) : undefined;
  },
  async load(module: string) {
    const json = await file();
    const set = JSON.parse(json) as ReportSet;
    return set.reports.some((report) => report.module === module) ? json : null;
  },
  /** That of the shown result, so it is current. */
  async digest() {
    return (JSON.parse(await file()) as ReportSet).reports[0]!.digest;
  },
  run(module: string, progress: { onmessage(step: unknown): void }) {
    progress.onmessage({ module, device: 'dn2', stage: 'Knobs', done: 7, total: 24 });
    if (query().get('dsprun') === 'hold') return new Promise<string>(() => {});
    return file();
  },
};
