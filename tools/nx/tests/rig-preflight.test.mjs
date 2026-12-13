// The rig preflight on synthetic graphs: a declared pack needs a file or a building dependency, a device without prebuilt images needs
// the patchkit runner and build, and a normal device run passes.
import { describe, expect, it } from 'vitest';
import { allDeviceRuns, deviceRunProblems, preflight } from '../rig-preflight.mjs';

const facts = (files = []) => ({
  cells: new Set(['devx', 'devy']),
  exists: (glob) =>
    files.some((f) =>
      new RegExp(`^${glob.replace(/\./g, '\\.').replace('[ms]', '[ms]').replace(/\*/g, '.*')}$`).test(f),
    ),
  modulesUnderTest: new Map(),
});
const deviceRun = (device, { declared = '', live = '1', dependsOn = ['patchkit:cli', 'x/mod:pack'] } = {}) => ({
  executor: 'nx:run-commands',
  dependsOn,
  options: {
    command: 'pnpm test ../../p/a.device.test.ts',
    env: { DIGI_DEVICE: device, DIGI_PATCHKIT_LIVE: live, DIGI_DECLARED_ARTIFACTS: declared },
  },
});
const graph = (target, extra = {}) =>
  new Map([
    ['p', { [`test-device--a--${target.options.env.DIGI_DEVICE}`]: target }],
    [
      'patchkit',
      {
        cli: { outputs: ['{workspaceRoot}/dist/patchkit/patchkit'] },
        ports: { outputs: ['{workspaceRoot}/dist/ports'] },
      },
    ],
    ['x/mod', { pack: { outputs: ['{workspaceRoot}/dist/modules/devx/mod.dkm'] } }],
    ...Object.entries(extra),
  ]);
const run = (device, opts, files) => {
  const target = deviceRun(device, opts);
  const id = `p:test-device--a--${device}`;
  return deviceRunProblems(id, graph(target), facts(files)).map((p) => p.problem);
};

describe('rig preflight', () => {
  it('passes a normal device run whose declared pack a dependency builds', () => {
    expect(run('devx', { declared: 'pack:mod' })).toEqual([]);
  });

  it('fails a declared pack that no file or dependency provides for the device', () => {
    const [problem] = run('devy', { declared: 'pack:mod' });
    expect(problem).toMatch(/pack mod for devy/);
  });

  it('accepts a declared pack that exists on disk', () => {
    expect(run('devy', { declared: 'pack:mod' }, ['dist/modules/devy/mod.dkm'])).toEqual([]);
  });

  it('fails a declared port file that nothing builds', () => {
    expect(run('devx', { declared: 'port' })[0]).toMatch(/port files for devx/);
    const target = deviceRun('devx', { declared: 'port', dependsOn: ['patchkit:cli', 'patchkit:ports'] });
    expect(deviceRunProblems('p:test-device--a--devx', graph(target), facts())).toEqual([]);
  });

  it('fails a device without prebuilt images whose device run has no runner or no patchkit dependency', () => {
    const noImages = { ...facts(), cells: new Set(['devx', 'devy']) };
    const notLive = deviceRunProblems('p:test-device--a--devz', graph(deviceRun('devz', { live: '' })), noImages);
    expect(notLive.map((p) => p.problem).join('\n')).toMatch(/needs patchExec/);
    const noDep = deviceRunProblems(
      'p:test-device--a--devz',
      graph(deviceRun('devz', { dependsOn: ['x/mod:pack'] })),
      noImages,
    );
    expect(noDep.map((p) => p.problem).join('\n')).toMatch(/patchkit build/);
    expect(deviceRunProblems('p:test-device--a--devz', graph(deviceRun('devz')), noImages)).toEqual([]);
  });

  it('expands a no-op parent to its device runs and reports compact fields', () => {
    const configs = graph(deviceRun('devy', { declared: 'pack:mod' }));
    configs.get('p')['test-device--a'] = { executor: 'nx:noop', dependsOn: ['p:test-device--a--devy'] };
    const { deviceRuns, problems } = preflight(['p:test-device--a'], configs, facts());
    expect(deviceRuns).toEqual(['p:test-device--a--devy']);
    expect(problems[0]).toMatchObject({ file: 'p/a.device.test.ts', deviceRun: 'p:test-device--a--devy' });
  });

  it('checks the device run of a project with one device test file (no file part in the target)', () => {
    const configs = new Map(graph(deviceRun('devy', { declared: 'pack:mod' })));
    const single = configs.get('p')['test-device--a--devy'];
    configs.set('p', { 'test-device--devy': single });
    expect(allDeviceRuns(configs)).toEqual(['p:test-device--devy']);
    const { deviceRuns, problems } = preflight(['p:test-device--devy'], configs, facts());
    expect(deviceRuns).toEqual(['p:test-device--devy']);
    expect(problems[0]?.problem).toMatch(/pack mod for devy/);
  });

  it('reports a target a no-op parent names that does not exist (Nx would skip it silently)', () => {
    const configs = graph(deviceRun('devy', { declared: 'pack:mod' }));
    configs.set('gate', {
      set: { executor: 'nx:noop', dependsOn: [{ projects: ['p'], target: 'test-device--gone--devy' }] },
    });
    const { deviceRuns, problems } = preflight(['gate:set'], configs, facts());
    expect(deviceRuns).toEqual([]);
    expect(problems).toEqual([expect.objectContaining({ file: 'gate:set', deviceRun: 'p:test-device--gone--devy' })]);
  });
});
