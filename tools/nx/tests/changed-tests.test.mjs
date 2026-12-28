// The test:changed plan on a synthetic graph: the gate's pairs become one command, the other-device runs a second, and the rig
// preflight line counts both and lists a problem.
import { describe, expect, it } from 'vitest';
import {
  commitReport,
  devicePlan,
  gateReport,
  affectedIntegration,
  planLines,
  unrunIntegration,
} from '../changed-tests.mjs';

const deviceRun = (device, declared = '') => ({
  executor: 'nx:run-commands',
  dependsOn: ['patchkit:cli'],
  options: {
    command: 'pnpm test ../../p/a.device.test.ts',
    env: { DIGI_DEVICE: device, DIGI_PATCHKIT_LIVE: '1', DIGI_DECLARED_ARTIFACTS: declared },
  },
});
const projects = (declared) => [
  {
    name: 'p',
    config: { 'test-device--a--dn2': deviceRun('dn2', declared), 'test-device--a--dt2': deviceRun('dt2') },
    targets: ['test-device--a--dn2', 'test-device--a--dt2'],
  },
  { name: 'patchkit', config: { cli: { outputs: ['{workspaceRoot}/dist/patchkit/patchkit'] } }, targets: ['cli'] },
];
const facts = { cells: new Set(['dn2', 'dt2']), exists: () => false, modulesUnderTest: new Map() };
const pair = (target) => ({ project: 'p', target });

const basicCheck = { project: 'gate-device-check-basic', target: 'device' };

describe('test:changed device plan', () => {
  const x = pair('test-device--a--dn2');
  const y = pair('test-device--a--dt2');

  it('prints the primary device runs as the command now and the rest as merge information', () => {
    const plan = devicePlan({ pairs: [x, y, basicCheck], primary: 'dn2', projects: projects(), facts });
    expect(plan.now).toBe('pnpm nx:pilot run-many -t test-device--a--dn2 -p p');
    expect(plan.merge).toEqual({ deviceRuns: ['p:test-device--a--dt2'], basicCheck: true });
    const lines = planLines(plan);
    expect(lines[0]).toBe('test:changed: rig preflight: 2 device runs, 0 problems');
    expect(lines[2]).toBe('  pnpm nx:pilot run-many -t test-device--a--dn2 -p p');
    expect(lines[3]).toBe(
      'test:changed: at merge, the gate also runs: 1 other-device runs (p:test-device--a--dt2) and the basic device check',
    );
  });

  it('prints no command from 10 device runs up, across the joined launches too', () => {
    const planOf = (count) => {
      const targets = Array.from({ length: count }, (_, i) => `test-device--t${i}--dn2`);
      const nodes = [{ name: 'p', config: {}, targets }];
      return planLines(devicePlan({ pairs: targets.map(pair), primary: 'dn2', projects: nodes, facts }));
    };
    expect(planOf(9).join('\n')).toContain('pnpm nx:pilot run-many');
    const many = planOf(10).join('\n');
    expect(many).not.toContain('nx:pilot');
    expect(many).toContain('10 device runs: they run once at the end with `mise run test:all`');
  });

  it('prints no merge line when the gate adds nothing', () => {
    const lines = planLines(devicePlan({ pairs: [x], primary: 'dn2', projects: projects(), facts }));
    expect(lines.join('\n')).not.toMatch(/at merge/);
  });

  it('lists a preflight problem and says when nothing is selected', () => {
    const bad = devicePlan({ pairs: [x], primary: 'dn2', projects: projects('pack:missing'), facts });
    expect(planLines(bad)[0]).toBe('test:changed: rig preflight: 1 device runs, 1 problems');
    expect(planLines(bad)[1]).toMatch(/declared pack missing for dn2/);
    const none = devicePlan({ pairs: [], primary: 'dn2', projects: projects(), facts });
    expect(planLines(none)).toContain('test:changed: no primary-device test selected');
  });
});

describe('test:changed unrun integration tests', () => {
  const nodes = [
    { name: 'core/scenarios', tags: [], targets: ['rust-tests'] },
    { name: 'hermetic', tags: ['rust-cached'], targets: ['rust-tests'] },
    { name: 'web', tags: [], targets: ['test-host-c', 'test-wasm', 'lint'] },
  ];
  const affected = new Set([
    'core/scenarios:rust-tests',
    'hermetic:rust-tests',
    'web:test-host-c',
    'web:test-wasm',
    'web:lint',
    'gone:test-wasm',
  ]);

  it('keeps the affected integration targets that the changed level does not run', () => {
    expect(unrunIntegration({ affected, projects: nodes, ran: ['test-host-c', 'lint'] })).toEqual([
      { project: 'core/scenarios', target: 'rust-tests' },
      { project: 'web', target: 'test-wasm' },
    ]);
  });

  it('says the list could not be computed when the query fails, never none', async () => {
    expect(await affectedIntegration('/nowhere', 'main', undefined, async () => ({ status: 1 }))).toBeNull();
    const lines = planLines(devicePlan({ pairs: [], primary: 'dn2', projects: nodes, facts, integration: null }));
    expect(lines.at(-1)).toMatch(/could not be computed/);
    expect(lines.join('\n')).not.toMatch(/no affected integration test/);
  });

  it('names a test whose build a host-proven change reaches (no cut of reach)', () => {
    // plain affected holds the assembly test of a change that the device selection's cut drops
    const found = unrunIntegration({ affected: new Set(['web:test-wasm']), projects: nodes, ran: [] });
    expect(found).toEqual([{ project: 'web', target: 'test-wasm' }]);
  });

  it('prints the names and the one command, or one short line', () => {
    const found = unrunIntegration({ affected, projects: nodes, ran: ['test-host-c', 'lint'] });
    const lines = planLines(devicePlan({ pairs: [], primary: 'dn2', projects: nodes, facts, integration: found }));
    expect(lines.join('\n')).toMatch(
      /2 affected integration tests not run here \(information, not a failure\): core\/scenarios:rust-tests web:test-wasm/,
    );
    expect(lines.at(-1)).toMatch(/^ {2}to run exactly those: pnpm nx:pilot run-many .*rust-tests/);
    expect(planLines(devicePlan({ pairs: [], primary: 'dn2', projects: nodes, facts })).at(-1)).toBe(
      'test:changed: no affected integration test left unrun',
    );
  });
});

describe('test:changed gate report', () => {
  it('is one line on a pass', () => {
    expect(gateReport('✔ a:b  at 1 s\n✔ c:d  at 2 s\nProfile\n', '', 0)).toEqual([
      'test:changed: unit and static tasks passed (2 tasks)',
    ]);
  });

  it('counts the test tasks left to CI, and says when the query failed', () => {
    expect(gateReport('gate: by folder: 3 test tasks here, 52 left to CI\n✔ a:b\n', '', 0)).toEqual([
      'test:changed: 3 test tasks passed, 52 left to CI (mise run test runs them here)',
    ]);
    const note = '1 changed files have no test of their own: sdk/decl (1)';
    expect(gateReport(`gate: by folder: 1 test tasks here, 2 left to CI; ${note}\n`, '', 0)).toEqual([
      `test:changed: 1 test tasks passed, 2 left to CI (mise run test runs them here); ${note}`,
    ]);
    expect(gateReport('gate: by folder: ran wide: the query failed (x)\n', '', 0)).toEqual([
      'test:changed: unit and static tasks passed (0 tasks)',
      'test:changed: ran wide: the query failed (x)',
    ]);
  });

  it('keeps the by-folder note on a failure', () => {
    for (const note of ['ran wide: the query failed (x)', '1 test tasks here, 2 left to CI']) {
      const out = `gate: by folder: ${note}\n✖ c:d\nnx: 0 ok, 1 failed\n`;
      expect(gateReport(out, '', 1)).toContain(`test:changed: ${note}`);
    }
  });

  it('keeps the failure block up to the Nx summary and drops the run summary', () => {
    const out = ['✔ a:b', '✖ c:d  at 3 s', '  | Error: boom', 'nx: 1 ok, 1 failed, 3 s', 'gate trace: wall'].join('\n');
    expect(gateReport(out, '', 1)).toEqual([
      '✖ c:d  at 3 s',
      '  | Error: boom',
      'nx: 1 ok, 1 failed, 3 s',
      'test:changed: unit and static tasks FAILED (1 passed)',
    ]);
  });
});

describe('commitReport', () => {
  it('checks nothing without commits ahead', () => {
    expect(commitReport(0, 1, '')).toEqual([]);
  });
  it('names the rejected modules under test on one line', () => {
    const output = '⧗   input: style(tools): tidy\n✖   type must be one of [feat, fix]\n⧗   input: fix(tools): ok x';
    expect(commitReport(2, 1, output)).toEqual([
      'test:changed: commit messages FAILED commitlint: style(tools): tidy | fix(tools): ok x',
    ]);
  });
});
