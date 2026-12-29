import { describe, expect, it } from 'vitest';
import { asksExplain, explainOnly, refusalOf, renderCommand, shardCommand } from '../gate-command.mjs';
import { PINNED, planShard } from '../shard-plan.mjs';

const graphOf = (ids) => ({
  tasks: {
    tasks: Object.fromEntries(ids.map((id) => [id, { target: { target: id.split(':')[1] } }])),
    dependencies: {},
  },
});
const projects = ['workspace', ...Array.from({ length: 20 }, (_, i) => `pkg-${i}`)];
const main = graphOf(projects.flatMap((p) => [`${p}:lint`, `${p}:test-host`]));
const rust = graphOf(projects.slice(1, 12).map((p) => `${p}:rust-tests`));
const mainCommand = { verb: 'affected', diff: ['--base', 'B'], targets: ['lint', 'test-host'], flags: ['--x'] };
const rustCommand = {
  verb: 'affected',
  diff: ['--base', 'B'],
  targets: ['rust-tests'],
  flags: ['--exclude', '!tag:rust-cached'],
};

const shardOf = (command, graph, n) => {
  const plan = planShard(graph, command.targets, n, 4);
  return { plan, part: shardCommand(command, plan.projects) };
};

describe('gate command shards', () => {
  it('renders one way, with or without a shard', () => {
    expect(renderCommand(mainCommand)).toEqual(['affected', '--base', 'B', '-t', 'lint,test-host', '--x']);
    expect(renderCommand(shardCommand(mainCommand, ['a', 'b']))).toEqual([
      'run-many',
      '-t',
      'lint,test-host',
      '--x',
      '--projects',
      'a,b',
    ]);
  });

  it('renders without a shard as the gate did before: the diff, -t targets, then the flags', () => {
    // `affected` for the test level: the gate's base, `-t` the joined targets, the given flags.
    const diff = ['--base', 'abc', '--head', 'def'];
    const flags = ['--parallel=3', '--verbose'];
    const targets = ['lint', 'test-host'];
    expect(renderCommand({ verb: 'affected', diff, targets, flags })).toEqual([
      'affected',
      ...diff,
      '-t',
      targets.join(','),
      ...flags,
    ]);
    // `run-many` for a merge tier: no diff.
    expect(renderCommand({ verb: 'run-many', diff: [], targets, flags })).toEqual([
      'run-many',
      '-t',
      targets.join(','),
      ...flags,
    ]);
    // A raw command (no level): the flags as given.
    expect(renderCommand({ verb: 'affected', flags: ['-t', 'lint', '--base=x'] })).toEqual([
      'affected',
      '-t',
      'lint',
      '--base=x',
    ]);
  });

  it('drops the diff flags from a shard command, whatever form they take', () => {
    const flags = ['--base', 'a', '--x', '--files', 'f1', 'f2', '--head=h', '--y', '--files=g', '--head', 'h2'];
    const part = shardCommand({ ...mainCommand, flags }, ['p']);
    expect(part.flags).toEqual(['--x', '--y']);
  });

  it('pins the workspace project to its shard', () => {
    for (const n of [1, 2, 3, 4]) {
      const has = shardOf(mainCommand, main, n).plan.projects.includes('workspace');
      expect(has).toBe(n === PINNED.workspace);
    }
  });

  it('partitions the two commands independently, each task once', () => {
    for (const [command, graph] of [
      [mainCommand, main],
      [rustCommand, rust],
    ]) {
      const all = [1, 2, 3, 4].flatMap((n) => shardOf(command, graph, n).plan.tasks);
      expect(all.toSorted()).toEqual(Object.keys(graph.tasks.tasks).toSorted());
    }
    const parts = [1, 2, 3, 4].map((n) => shardOf(rustCommand, rust, n).part).filter(Boolean);
    expect(parts.map((part) => part.targets)).toEqual(parts.map(() => ['rust-tests']));
  });

  it('gives an empty shard no command', () => {
    const tiny = graphOf(['pkg-0:lint']);
    const empty = [1, 2, 3, 4].map((n) => shardOf({ ...mainCommand, targets: ['lint'] }, tiny, n).part);
    expect(empty.filter(Boolean)).toHaveLength(1);
  });
});

describe('gate command explain', () => {
  it.each(['--explain', '--explain=/tmp/plan.json'])('lets no command of the plan run a task with %s', (flag) => {
    expect(asksExplain(['--all-affected', flag])).toBe(true);
    const commands = explainOnly([{ ...mainCommand, flags: [flag] }, rustCommand]).map(renderCommand);
    for (const args of commands) expect(asksExplain(args)).toBe(true);
    expect(commands[0].filter((a) => a.startsWith('--explain'))).toEqual([flag]);
    // a FILE is written by the first command only: a second writer would overwrite it
    expect(commands[1].at(-1)).toBe('--explain');
  });
});

describe('arguments the gate does not honour', () => {
  it('are refused wherever they stand, with the command that runs the named tasks', () => {
    expect(refusalOf(['run-many', '-t', 'lint', '-p', 'a'])).toContain('node tools/nx/nx.mjs run-many -t lint -p a');
    expect(refusalOf(['--verbose', 'run-many', '-t', 'lint'])).toContain('nx.mjs run-many --verbose -t lint');
    expect(refusalOf(['-t', 'lint', '-plint'])).toContain('nx.mjs run-many -t lint -plint');
    expect(refusalOf(['-t', 'lint', '--projects=a'])).toBeDefined();
    expect(refusalOf(['a:lint'])).toContain('nx.mjs run a:lint');
    expect(refusalOf(['-t', 'lint', '--base', 'B', '--files', 'x', 'y', '--exclude', 'run'])).toBeUndefined();
    expect(refusalOf(['-p', 'a'], { runMany: true })).toBeUndefined();
  });
});
