// The running functions as a view of the list: the same component draws them, and a new window changes its
// rows without a new list, so the place and the focus stay.
import { createMemo } from 'solid-js';
import type { FirmwareDatabase, FirmwareRow } from '@digi/workbench-core/host/firmware-index.ts';
import type { ResultView } from '../exploration';

export function createRunningView(rows: () => FirmwareRow[], databases: () => FirmwareDatabase[]): ResultView {
  let changes = 0;
  const loads = createMemo(() => (rows(), ++changes));
  return {
    loads,
    pages: {
      head: () => ({
        revision: 'running',
        sections: [{ id: 'main', count: rows().length }],
        offset: 0,
        rows: [],
        via: null,
        databases: databases(),
      }),
      row: (index) => rows()[index],
    },
    load: () => {},
    failure: () => undefined,
    retry: () => {},
    place: { scrollTop: 0, cursor: 0 },
  };
}
