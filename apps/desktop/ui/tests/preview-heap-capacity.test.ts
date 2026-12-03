// The preview's simulated CAPACITY follows the device file: a `core.heap` pool only on a device whose runtime memory is the firmware heap, as the runtime answers.
import { expect, it } from 'vitest';
import { poolOf } from '@digi/dk-session';
import { registry, runtimeDeviceIds } from '@digi/workbench-core/data/device-profiles.ts';
import { heapCapacity } from '../preview/heap-capacity';

it.each(runtimeDeviceIds)('%s has a heap pool exactly when its runtime memory is the firmware heap', (device) => {
  const heap = poolOf(heapCapacity(device), 'core.heap');
  if (registry.get(device).runtimeBuffers === 'heap') {
    expect(heap?.limit).toBeGreaterThan(0);
    expect(heap!.used).toBeLessThanOrEqual(heap!.limit);
    expect(heap!.largest).toBeLessThanOrEqual(heap!.limit - heap!.used);
  } else expect(heap).toBeUndefined();
});
