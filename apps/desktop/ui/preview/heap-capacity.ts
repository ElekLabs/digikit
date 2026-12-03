// The firmware-heap pool of the preview's simulated CAPACITY. The runtime reports `core.heap` with a limit only on a device whose runtime memory comes from the firmware heap
// (`[memory] runtime_buffers = "heap"` of its device file) and with limit 0 otherwise, so the fake reads the same device data and does the same.
import { poolHash, type PoolEntry } from '@digi/dk-session';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';

const MiB = 1024 * 1024;

/** One pool `<owner>.<name>` of the fake's CAPACITY reply (a budget pool unless `limitKind` says otherwise). */
export function pool(id: string, limit: number, used: number, largest = 0, limitKind = 2): PoolEntry {
  const [owner, name] = [id.slice(0, id.indexOf('.')), id.slice(id.indexOf('.') + 1)];
  return { owner: poolHash(owner), name: poolHash(name), limit, used, largest, limitKind };
}

/** The `core.heap` pool for a device whose runtime memory is the firmware heap, else none; `used` is what the runtime and the firmware hold (the fake's own figure). */
export function heapCapacity(device: string, used = 4 * MiB): PoolEntry[] {
  if (registry.get(device).runtimeBuffers !== 'heap') return [];
  return [pool('core.heap', 32 * MiB, used, 32 * MiB - used)];
}
