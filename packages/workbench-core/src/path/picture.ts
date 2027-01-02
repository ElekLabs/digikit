// One picture of a source's signal path, ready to draw: the graph of the topology with the places that
// `scripts/path-layout.ts` calculated for it.
import type { Topology, TopologyNode } from '@digi/devices/topology';
import file from './gen/places.json' with { type: 'json' };
import { smallStage } from './box-size.ts';
import type { Frame } from './frames.ts';
import { graphOf } from './graph.ts';
import type { Places, Point, Rect } from './layout.ts';
import { lineKey, type Line } from './lines.ts';

export interface Box {
  node: TopologyNode;
  at: Rect;
  small: boolean;
}

/** A box on its own, or a frame with its boxes; their places count from the frame's left top corner. */
export type Part = { box: Box; frame?: undefined } | { frame: Frame & { at: Rect }; boxes: Box[] };

export interface Picture {
  width: number;
  height: number;
  /** In reading order: from the top, then from the left. */
  boxes: Box[];
  frames: (Frame & { at: Rect })[];
  /** The same boxes as they are drawn, in reading order. */
  parts: Part[];
  lines: (Line & { points: Point[] })[];
}

const places = file as unknown as Record<string, Record<string, Places>>;

/** `stem`: the file stem of the device. */
export function pictureOf(topology: Topology, stem: string, source: string): Picture | undefined {
  const at = places[stem]?.[source];
  if (!at) return;
  const graph = graphOf(topology, source);
  const fed = new Set(graph.edges.map((edge) => edge.to));
  const boxes = graph.nodes
    .map((node) => ({ node, at: at.boxes[node.id]!, small: smallStage(node, !fed.has(node.id)) }))
    .toSorted((a, b) => reading(a.at, b.at));
  const frames = graph.frames.map((frame) => ({ ...frame, at: at.frames[frame.id]! }));
  return {
    width: at.width,
    height: at.height,
    boxes,
    frames,
    parts: partsOf(boxes, frames),
    lines: graph.lines.map((line) => ({ ...line, points: at.lines[lineKey(line)]! })),
  };
}

const reading = (a: Rect, b: Rect) => a[1] - b[1] || a[0] - b[0];

function partsOf(boxes: readonly Box[], frames: readonly (Frame & { at: Rect })[]): Part[] {
  const framed = new Set(frames.flatMap((frame) => frame.members));
  const inFrame = ({ at: [x, y] }: Frame & { at: Rect }, box: Box): Box => ({
    ...box,
    at: [box.at[0] - x, box.at[1] - y, box.at[2], box.at[3]],
  });
  const parts: Part[] = [
    ...boxes.filter((box) => !framed.has(box.node.id)).map((box) => ({ box })),
    ...frames.map((frame) => ({
      frame,
      boxes: boxes.filter((box) => frame.members.includes(box.node.id)).map((box) => inFrame(frame, box)),
    })),
  ];
  const place = (part: Part) => (part.frame ? part.frame.at : part.box.at);
  return parts.toSorted((a, b) => reading(place(a), place(b)));
}
