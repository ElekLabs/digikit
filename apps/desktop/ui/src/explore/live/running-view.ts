// The running functions as a view of the list: the same component draws them, and a new window changes its
// rows without a new list, so the place and the focus stay. It holds the order while the person is in the list.
import { createMemo, createSignal } from 'solid-js';
import type { FirmwareDatabase } from '@digi/workbench-core/host/firmware-index.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import type { ResultView } from '../exploration';
import { percent } from './live-highlight';
import { keepOrder, passes, type RunningFilters, type RunningRow } from './running-rows';

export function createRunningView(deps: {
  /** In the order a list nobody is in takes. */
  rows(): RunningRow[];
  filters(): RunningFilters;
  /** The share of each function by `functionKey`; empty while no cost is measured. */
  shares(): ReadonlyMap<string, number>;
  release(): string;
  databases(): FirmwareDatabase[];
}): ResultView {
  const [held, setHeld] = createSignal(false);
  const rows = createMemo<RunningRow[]>((shown) => {
    const next = deps.rows();
    if (!held()) return next;
    const filters = deps.filters();
    return keepOrder(
      shown.filter((row) => passes(row, filters)),
      next,
    );
  }, []);
  const most = createMemo(() => Math.max(0, ...deps.shares().values()));
  let changes = 0;
  const loads = createMemo(() => (rows(), deps.shares(), ++changes));
  return {
    loads,
    pages: {
      head: () => ({
        revision: 'running',
        sections: [{ id: 'main', count: rows().length }],
        offset: 0,
        rows: [],
        via: null,
        databases: deps.databases(),
      }),
      row: (index) => rows()[index],
    },
    load: () => {},
    failure: () => undefined,
    retry: () => {},
    hold: setHeld,
    cost(row) {
      if (row.kind !== 'function' || !deps.shares().size) return;
      const share = deps.shares().get(functionKey({ release: deps.release(), cpu: row.cpu, entry: row.entry })) ?? 0;
      return { text: percent(share), part: most() ? share / most() : 0 };
    },
    place: { scrollTop: 0, cursor: 0 },
  };
}
