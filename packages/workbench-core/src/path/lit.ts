// What a selected box lights: the lines that stand for one of its edges, and the boxes at their other ends.
import type { Line } from './lines.ts';

export function litBy<L extends Line>(lines: readonly L[], id: string): { lines: Set<L>; boxes: Set<string> } {
  const touches = (edge: { from: string; to: string }) => edge.from === id || edge.to === id;
  const found = lines.filter((line) => line.edges.some(touches));
  const boxes = found.flatMap((line) => line.edges.filter(touches).flatMap((edge) => [edge.from, edge.to]));
  return { lines: new Set(found), boxes: new Set([id, ...boxes]) };
}
