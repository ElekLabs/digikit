import { describe, expect, it } from 'vitest';
import { renderCommand, shardCommand } from '../gate-command.mjs';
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
