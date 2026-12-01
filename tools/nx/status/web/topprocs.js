// The "Top processes" rows as table cells. Pure (no DOM).
import { duration } from './layout.js';

// A group row of the snapshot (`top`) as { name, cores, age, where, task }: "yes ×11", "6.9", "3m", attribution.
export const topRow = (r) => ({
  name: `${r.name}${r.count > 1 ? ` ×${r.count}` : ''}`,
  cores: r.cores,
  age: duration(r.ageS),
  where:
    r.scope === 'lane'
      ? `${r.lane.split('/').pop()}${r.task ? ` · ${r.task}` : ''}`
      : `${r.scope}${r.parent ? ` · parent ${r.parent.name} (${r.parent.pid})` : ''}${r.tty ? ` · ${r.tty}` : ''}`,
  outside: r.scope !== 'lane',
});
