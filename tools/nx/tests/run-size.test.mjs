// The nextest thread count follows the run size (tools/nx/resources.mjs nextestThreads, tools/nx/nx.mjs runSize).
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { EMU_SLOT } from '../device-tests.mjs';
import { isEmulatorBounded, parseGraph } from '../heavy-tasks.mjs';
import { gateEnv, graphArgs, needsHeavySlot, runSize, runTags } from '../nx.mjs';
import { nextestThreads } from '../resources.mjs';

describe('runSize', () => {
  it('counts a single target run as one task', () => {
    expect(runSize(['run', 'patchkit:rust-tests-integration'])).toBe(1);
    expect(runSize(['run', 'patchkit:rust-tests', '--skip-nx-cache'])).toBe(1);
    expect(runSize(['patchkit:rust-tests'])).toBe(1);
  });
  it('multiplies explicit projects and targets in run-many', () => {
    expect(runSize(['run-many', '-t', 'rust-tests', '-p', 'a,b'])).toBe(2);
    expect(runSize(['run-many', '--targets=x,y', '--projects=a,b,c'])).toBe(6);
  });
  it('cannot tell for affected, all projects, patterns and exclusions', () => {
    expect(runSize(['affected', '-t', 'rust-tests'])).toBe(Infinity);
    expect(runSize(['run-many', '-t', 'rust-tests'])).toBe(Infinity);
    expect(runSize(['run-many', '-t', 'rust-tests', '-p', 'a,tag:x'])).toBe(Infinity);
    expect(runSize(['run-many', '-t', 'rust-tests', '-p', 'a*'])).toBe(Infinity);
    expect(runSize(['run-many', '-t', 'rust-tests', '-p', 'a', '--exclude', 'b'])).toBe(Infinity);
  });
});

describe('nextestThreads with idle cores', () => {
  it('caps a narrow run by the idle cores minus the reserve, with a floor of two', () => {
    expect(nextestThreads(12, 1, undefined, { idle: 11.6, keep: 4 })).toBe(7);
    expect(nextestThreads(12, 1, undefined, { idle: 20, keep: 4 })).toBe(12);
    expect(nextestThreads(12, 1, undefined, { idle: 3, keep: 4 })).toBe(2);
    expect(nextestThreads(12, 2, undefined, { idle: 6, keep: 0 })).toBe(6);
    expect(nextestThreads(12, 2, undefined, { idle: 5.9, keep: 0 })).toBe(5);
  });
  it('lets the override win and leaves a wide run at two', () => {
    expect(nextestThreads(12, 1, '9', { idle: 0, keep: 4 })).toBe(9);
    expect(nextestThreads(12, 50, undefined, { idle: 30, keep: 0 })).toBe(2);
  });
});

describe('nextestThreads', () => {
  it('gives a narrow run its share of the budget', () => {
    expect(nextestThreads(12, 1)).toBe(12);
    expect(nextestThreads(12, 2)).toBe(6);
    expect(nextestThreads(12, 3)).toBe(4);
    expect(nextestThreads(2, 1)).toBe(2);
  });
  it('keeps 2 in a wide or unknown run', () => {
    expect(nextestThreads(12, 4)).toBe(2);
    expect(nextestThreads(12, Infinity)).toBe(2);
  });
  it('takes the override and rejects a bad one', () => {
    expect(nextestThreads(12, Infinity, '7')).toBe(7);
    expect(() => nextestThreads(12, 1, '0')).toThrow(/DIGI_NEXTEST_THREADS/);
    expect(() => nextestThreads(12, 1, 'x')).toThrow(/DIGI_NEXTEST_THREADS/);
  });
});

describe('gateEnv', () => {
  it('drops DIGI_KEPT_TEST exported in the shell, so a gate run never attaches to a kept daemon', () => {
    expect(gateEnv({ DIGI_KEPT_TEST: '1', PATH: '/bin' })).toEqual({ PATH: '/bin' });
  });
});

describe('needsHeavySlot', () => {
  // A graph as `nx ... --graph=stdout` prints it, reduced to what the decision reads: [project, target, command | 'noop'].
  const graphOf = (...tasks) => ({
    graph: {
      nodes: Object.fromEntries(
        tasks.map(([project, target, command]) => [
          project,
          {
            data: {
              tags: [],
              targets: {
                [target]:
                  command === 'noop' ? { executor: 'nx:noop' } : { executor: 'nx:run-commands', options: { command } },
              },
            },
          },
        ]),
      ),
    },
    tasks: {
      tasks: Object.fromEntries(
        tasks.map(([project, target]) => [`${project}:${target}`, { target: { project, target } }]),
      ),
    },
  });
  const answer = (graph) => () => `Creating project graph\n${JSON.stringify(graph)}\n`;
  const args = ['affected', '-t', 'test-device', '--base', 'origin/main'];
  const slot = (graph) => needsHeavySlot(args, answer(graph));
  const device = ['core/a', 'test-device--settings--dn2', `${EMU_SLOT} pnpm test`];

  it('asks for the run graph with the run own arguments', () => {
    let seen;
    needsHeavySlot(args, (a) => ((seen = a), JSON.stringify(graphOf())));
    expect(seen).toEqual([...args, '--graph=stdout']);
  });
  it('puts the graph flag before `--`, which forwards the rest to the tasks', () => {
    expect(graphArgs(['run-many', '-t', 'x', '--', '--grep', 'a'])).toEqual([
      'run-many',
      '-t',
      'x',
      '--graph=stdout',
      '--',
      '--grep',
      'a',
    ]);
  });
  it('reads the graph from the first line that starts with a brace', () => {
    expect(parseGraph('note {x}\n{"a":\n1}\n')).toEqual({ a: 1 });
  });
  it('knows an emulator-bounded command by its own command after setup commands only', () => {
    const real = `rm -rf d && export A="$B" && ${EMU_SLOT} pnpm test`;
    expect(isEmulatorBounded(`${EMU_SLOT} pnpm test`)).toBe(true);
    expect(isEmulatorBounded(real)).toBe(true);
    expect(isEmulatorBounded(`cargo build && ${EMU_SLOT} pnpm test`)).toBe(false);
    expect(isEmulatorBounded(`${EMU_SLOT} -- x && cargo build`)).toBe(false);
    expect(isEmulatorBounded(`cd a; ${EMU_SLOT} -- x`)).toBe(true);
    expect(isEmulatorBounded(`echo ${EMU_SLOT}`)).toBe(false);
    expect(isEmulatorBounded(undefined)).toBe(false);
  });
  it('reads the real Nx graph shape: a device task is emulator-bounded, test-assembly is not', () => {
    const real = parseGraph(
      `Creating project graph\n${readFileSync(new URL('./fixtures/heavy-graph.json', import.meta.url), 'utf8')}`,
    );
    expect(slot(real)).toBe(true);
    const tasks = Object.fromEntries(
      Object.entries(real.tasks.tasks).filter(([, task]) => task.target.target !== 'test-assembly'),
    );
    expect(slot({ ...real, tasks: { ...real.tasks, tasks } })).toBe(false);
  });
  it('takes no slot for device tasks only, which emu-slot bounds', () => {
    expect(slot(graphOf(device))).toBe(false);
  });
  it('takes the slot for a heavy task that no emulator slot bounds', () => {
    expect(slot(graphOf(device, ['x', 'test-assembly', 'cargo test']))).toBe(true);
  });
  it('takes no slot for lint only, or for no task', () => {
    expect(slot(graphOf(['x', 'lint', 'oxlint']))).toBe(false);
    expect(slot(graphOf())).toBe(false);
  });
  it('looks through a noop parent to its device children', () => {
    expect(slot(graphOf(['p', 'test-device', 'noop'], device))).toBe(false);
  });
  it('takes the slot and says so when the call fails or its output is unreadable', () => {
    const lines = [];
    expect(
      needsHeavySlot(
        args,
        () => {
          throw new Error('boom\nmore');
        },
        (line) => lines.push(line),
      ),
    ).toBe(true);
    expect(
      needsHeavySlot(
        args,
        () => 'garbage',
        (line) => lines.push(line),
      ),
    ).toBe(true);
    expect(
      needsHeavySlot(
        args,
        () => '{"graph":',
        (line) => lines.push(line),
      ),
    ).toBe(true);
    expect(lines).toHaveLength(3);
    expect(lines[0]).toMatch(/^nx: .*boom$/);
  });
});

describe('runTags', () => {
  const query = () => JSON.stringify(['dkprof', 'core/runtime']);

  it.each([
    [['run', 'core/runtime:rust-tests'], ['rust-cached']],
    [['run-many', '-t', 'rust-tests', '-p', 'core/runtime,dkprof'], ['rust-cached']],
    [['run-many', '-t', 'rust-tests', '-p', 'core/runtime,periph'], []],
    [['run', 'core/runtime:test-assembly'], []],
  ])('%j takes the tag from the projects', (args, tags) => {
    expect(runTags(args, query)).toEqual(tags);
  });

  it('gives no tag when the graph cannot be read, so the run counts as heavy', () => {
    const broken = () => {
      throw new Error('no graph');
    };
    expect(runTags(['run', 'core/runtime:rust-tests'], broken)).toEqual([]);
  });
});
