// The firmware-heap pool of the preview's simulated CAPACITY. The runtime's memory comes from the firmware heap on every device, so the fake always reports `core.heap`.
import { poolHash, type PoolEntry } from '@digi/dk-session';

const MiB = 1024 * 1024;

/** One pool `<owner>.<name>` of the fake's CAPACITY reply (a budget pool unless `limitKind` says otherwise). */
export function pool(id: string, limit: number, used: number, largest = 0, limitKind = 2): PoolEntry {
  const [owner, name] = [id.slice(0, id.indexOf('.')), id.slice(id.indexOf('.') + 1)];
  return { owner: poolHash(owner), name: poolHash(name), limit, used, largest, limitKind };
}

/** The `core.heap` pool; `used` is what the runtime and the firmware hold (the fake's own figure). */
export function heapPool(used = 4 * MiB): PoolEntry {
  return pool('core.heap', 32 * MiB, used, 32 * MiB - used);
}
