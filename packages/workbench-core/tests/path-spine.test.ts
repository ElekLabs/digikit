import type { ElkNode } from 'elkjs/lib/elk-api.js';
import { expect, test } from 'vitest';
import { withSpine } from '../src/path/spine.ts';

test('the ends of many lines beside the main one stay inside their box', () => {
  const targets = ['main', 'b', 'c', 'd', 'e'];
  const edges = targets.map((to) => ({ id: to, sources: ['from'], targets: [to] }));
  const children = ['from', ...targets].map((id) => ({ id, width: 184, height: 46 }));
  /** A first layout that has the main line leftmost. */
  const first: ElkNode = {
    id: 'root',
    edges: edges.map((edge, at) => ({
      ...edge,
      sections: [{ id: edge.id, startPoint: { x: at, y: 0 }, endPoint: { x: at, y: 1 } }],
    })),
  };
  const out = withSpine({ id: 'root', children, edges }, first, new Set(['main']));
  const ends = out.children![0]!.ports!.map((port) => port.x!);
  expect(ends[0]).toBe(92);
  for (const x of ends) expect(x > 0 && x < 184).toBe(true);
  expect(ends).toEqual(ends.toSorted((a, b) => a - b));
});
