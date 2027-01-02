// The words of the line above the picture: what the numbers on the boxes are, and where they are from.
import { percent, type BoxCosts } from './box-costs.ts';

export interface LoadLineInput {
  /** When the capture that gives the numbers was taken; none without one. */
  takenAt?: number;
  costs?: BoxCosts;
  /** The selected target counts the load of the sound chip; none without a target. */
  targetCounts?: boolean;
  /** The selected target runs the release on the page. */
  targetRunsRelease: boolean;
  /** The release on which the picture was checked, when the page shows another one. */
  checkedOn?: string;
}

export interface LoadLine {
  total?: string;
  facts: string[];
}

const clock = (at: number) => new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });

export function loadLine(input: LoadLineInput): LoadLine {
  const checked = input.checkedOn ? [`Checked on OS ${input.checkedOn}.`] : [];
  const { takenAt, costs } = input;
  if (takenAt === undefined) {
    if (input.targetCounts === false) return { total: 'Load: not measured on a device yet.', facts: checked };
    const record = input.targetCounts && input.targetRunsRelease ? ['Record a profile to see the load.'] : [];
    return { total: 'Total load: not measured.', facts: [...record, ...checked] };
  }
  const total =
    costs &&
    (costs.ofBlock
      ? `Total load, all tracks: ${percent(costs.inBoxes + costs.notInBoxes)}.`
      : 'Share of the measured load, all tracks.');
  const elsewhere = costs ? [`${Math.round(costs.notInBoxes)} % elsewhere`] : [];
  return { total, facts: [`From capture, ${clock(takenAt)}.`, ...elsewhere, ...checked] };
}
