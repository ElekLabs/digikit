// The stage sums of one capture on the boxes of the signal path. A sum that several boxes share is never divided.
import type { StageReport } from '../profile/stage-table.ts';

export interface BoxCosts {
  /** Percent of a block with a calibration, else percent of the measured load. */
  ofBlock: boolean;
  /** The sum of each box that has one alone. */
  boxes: ReadonlyMap<string, number>;
  shared: { nodes: string[]; value: number }[];
  inBoxes: number;
  notInBoxes: number;
}

export function boxCosts(report: StageReport): BoxCosts {
  const ofBlock = report.total.pct_of_block !== undefined;
  const value = (count: { share: number; pct_of_block?: number }) =>
    ofBlock ? (count.pct_of_block ?? 0) : count.share;
  const boxes = new Map<string, number>();
  const shared = new Map<string, { nodes: string[]; value: number }>();
  let inBoxes = 0;
  let notInBoxes = value(report.unassigned);
  for (const row of report.rows) {
    const nodes = row.nodes ?? [];
    if (!nodes.length) {
      notInBoxes += value(row);
      continue;
    }
    inBoxes += value(row);
    if (nodes.length === 1) {
      boxes.set(nodes[0]!, (boxes.get(nodes[0]!) ?? 0) + value(row));
      continue;
    }
    const key = nodes.join();
    shared.set(key, { nodes, value: (shared.get(key)?.value ?? 0) + value(row) });
  }
  return { ofBlock, boxes, shared: [...shared.values()], inBoxes, notInBoxes };
}

export const percent = (value: number) => `${value.toFixed(1)} %`;

/** What a box says of its load: its own sum, and that it also has a part in a shared one; none where neither. */
export function boxLoad(costs: BoxCosts, id: string): string | undefined {
  const own = costs.boxes.get(id);
  const shared = costs.shared.some((sum) => sum.nodes.includes(id));
  if (own === undefined) return shared ? 'Shared' : undefined;
  return shared ? `${percent(own)} + shared` : percent(own);
}
