// One picture of a signal path, ready to draw: the graph of the topology with the places that
// `scripts/path-layout.ts` calculated for it.
import type { Topology, TopologyNode } from '@digi/devices/topology';
import file from './gen/places.json' with { type: 'json' };
import { smallStage } from './box-size.ts';
import type { Frame } from './frames.ts';
import { graphOf } from './graph.ts';
import type { Places, Point, Rect } from './layout.ts';
import { lineKey, type Line } from './lines.ts';

export interface Picture {
  width: number;
  height: number;
  /** In reading order: from the top, then from the left. */
  boxes: { node: TopologyNode; at: Rect; small: boolean }[];
  frames: (Frame & { at: Rect })[];
  lines: (Line & { points: Point[] })[];
}

const places = file as unknown as Record<string, Record<string, Places>>;

/** `stem`: the file stem of the device. */
export function pictureOf(topology: Topology, stem: string, kind: string): Picture | undefined {
  const at = places[stem]?.[kind];
  if (!at) return;
  const graph = graphOf(topology, kind);
  const fed = new Set(graph.edges.map((edge) => edge.to));
  const boxes = graph.nodes.map((node) => ({
    node,
    at: at.boxes[node.id]!,
    small: smallStage(node, !fed.has(node.id)),
  }));
  return {
    width: at.width,
    height: at.height,
    boxes: boxes.toSorted((a, b) => a.at[1] - b.at[1] || a.at[0] - b.at[0]),
    frames: graph.frames.map((frame) => ({ ...frame, at: at.frames[frame.id]! })),
    lines: graph.lines.map((line) => ({ ...line, points: at.lines[lineKey(line)]! })),
  };
}
