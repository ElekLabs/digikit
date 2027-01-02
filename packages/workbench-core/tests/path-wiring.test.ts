import { expect, test } from 'vitest';
import { topologies } from '@digi/devices/topology';
import { signalPath, type Path } from '../src/path/columns.ts';

const views = Object.entries(topologies).flatMap(([device, topology]) =>
  Object.keys(topology.paths).map((kind) => ({ device, kind, topology })),
);

/** The boxes at one end of a line: a box, or the boxes of a frame that the line leaves or enters. */
function ends(path: Path, id: string, end: 'from' | 'to'): string[] {
  const frame = path.frames.find((candidate) => candidate.id === id);
  if (!frame) return [id];
  if (!frame.chain) return frame.members;
  return end === 'from' ? frame.members.slice(-1) : frame.members.slice(0, 1);
}

test.each(views)('every edge is shown, and nothing shows an edge that is not there: $device, $kind', (view) => {
  const path = signalPath(view.topology, view.kind);
  const steps = path.columns.flatMap((column) => column.steps);
  const claimed = [
    ...path.lines.flatMap((line) =>
      ends(path, line.from, 'from').flatMap((a) => ends(path, line.to, 'to').map((b) => `${a}>${b}`)),
    ),
    ...steps.flatMap((step) => (step.next ? [`${step.next.from}>${step.next.to}`] : [])),
  ];
  const edges = path.edges.map((edge) => `${edge.from}>${edge.to}`);
  expect(claimed.filter((edge) => !edges.includes(edge))).toEqual([]);
  // the rest is said in words on the box that the edge leaves
  for (const edge of path.edges.filter((e) => !claimed.includes(`${e.from}>${e.to}`))) {
    expect(steps.find((step) => step.node.id === edge.from)?.note, `${edge.from}>${edge.to}`).toBeTruthy();
  }
});
