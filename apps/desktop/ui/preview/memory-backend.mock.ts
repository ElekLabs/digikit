// The Memory panel's backend in the preview (replaces ../src/memory-backend.ts): CAPACITY and MODULES of a fake device, for explicit layout fixtures. The state is in the address: `card=<device id>` (the device: its limits, its page rows and whether its runtime memory is the firmware heap come from its device file, `devices/*.toml`; default the first runtime device), `mem=pluck|full|empty|dsp` (what is loaded), `health=bad|damaged` (the health flags of the newest HEALTH entry):
//   pluck  Pluck and Remote control, and one module that is not in the library (the default)
//   full   a machine pair, an effect, a tool and the unknown module
//   empty  nothing loaded
//   dsp    Pluck, Wavetable and FM 4-op: the DSP memory is nearly full
//   split  as pluck, with the free CPU memory split in blocks (largest block 90 KiB)
//   over   as dsp, with the DSP memory used above its limit
// The fake answers as the runtime does: a HEAP row only on a device whose runtime memory is the firmware heap.
// The figures go through the app's own `buildBars`, so the picture is what a device with these modules shows.
import { stockFirmware } from '@digi/devices';
import { poolHash } from '@digi/dk-session';
import { isDeviceId, registry, runtimeDeviceIds } from '@digi/workbench-core/data/device-profiles.ts';
import { HEALTH_FLAG } from '@digi/dk-session/gen_host_dir';
import { buildBars, memoryWarning, type KnownModule } from '../src/memory-core';
import { heapCapacity, pool } from './heap-capacity';
import { PAUSED } from '../src/desktop-env';

export { PAUSED };
import { readMemory as readTargetMemory, type MemoryReading } from '../src/memory-backend';

const query = new URLSearchParams(location.search);
const asked = query.get('card') ?? '';
const device = registry.get(isDeviceId(asked) && runtimeDeviceIds.includes(asked) ? asked : runtimeDeviceIds[0]!);
const mem = query.get('mem');
const HEALTH_FLAGS: Record<string, number> = { bad: HEALTH_FLAG.HEAP_BAD, damaged: HEALTH_FLAG.MEMORY_DAMAGED };

const LOADED: Record<string, string[]> = {
  pluck: ['pluck', 'remote', 'someone/mystery'],
  full: ['sine', 'pluck', 'chorus', 'remote', 'someone/mystery'],
  empty: [],
  dsp: ['pluck', 'wavetable', 'fm4'],
  split: ['pluck', 'remote', 'someone/mystery'],
  over: ['pluck', 'wavetable', 'fm4'],
};
const KiB = 1024;

/** One claim of a module on the pool `<owner>.<name>`. */
const claim = (id: string, units: number) => ({
  owner: poolHash(id.slice(0, id.indexOf('.'))),
  pool: poolHash(id.slice(id.indexOf('.') + 1)),
  units,
});

const machine = (name: string, label: string, size: number, dsp: number): KnownModule => ({
  name,
  label,
  group: 'Machines',
  needs: {
    file_size: size * KiB,
    ARENA: 4096,
    ARENA_XFER: 2048,
    DSP_AREA: dsp * KiB,
    DSP_ALIGN: 8,
    claims: [claim('machines.types', 1), claim('machines.voice_rows', 1), claim('machines.param_rows', 4)],
  },
});
const known: KnownModule[] = [
  machine('sine', 'Sine', 18, 200),
  machine('pluck', 'Pluck', 42, 259),
  machine('wavetable', 'Wavetable Voyager with a rather long display name', 60, 420),
  machine('fm4', 'FM 4-op', 61, 600),
  { name: 'chorus', label: 'Chorus', group: 'Effects', needs: { ARENA: 4096 } },
  { name: 'remote', label: 'Remote control', group: 'Tools', needs: { ARENA: 4096 } },
];

export async function readMemory(...args: Parameters<typeof readTargetMemory>): Promise<MemoryReading> {
  if (!mem) return readTargetMemory(...args);
  const names = LOADED[mem] ?? [];
  const used = { arena: 0, dspArea: 0, types: 0, params: 0 };
  const units = (needs: KnownModule['needs'], id: string) =>
    needs?.claims
      ?.filter((c) => c.owner === poolHash(id.split('.')[0]!) && c.pool === poolHash(id.split('.')[1]!))
      .reduce((a, c) => a + c.units, 0) ?? 0;
  for (const n of names) {
    const m = known.find((module) => module.name === n);
    // a module that is not in the library takes arena, DSP memory and rows of its own (the panel shows them as "other")
    const needs = m?.needs ?? {
      ARENA: 12 * KiB,
      DSP_AREA: 40 * KiB,
      claims: [claim('machines.types', 1), claim('machines.param_rows', 2)],
    };
    used.arena += needs.ARENA ?? 0;
    used.dspArea += needs.DSP_AREA ?? 0;
    used.types += units(needs, 'machines.types');
    used.params += units(needs, 'machines.param_rows');
  }
  if (names.length) used.arena += 6 * KiB; // the runtime's own blocks
  const limit = (key: string) => device.limits[key] ?? 0;
  const free = (limit: number, u: number) => limit - u;
  const caps = [
    pool('core.modules', limit('modules'), names.length, 0, 0),
    pool('core.arena', limit('arena_bytes'), used.arena, free(limit('arena_bytes'), used.arena)),
    pool('core.dsp_area', device.dspAreaBytes ?? 0, used.dspArea, free(device.dspAreaBytes ?? 0, used.dspArea)),
    pool('machines.types', limit('machine_rows'), used.types, 0, 1),
    pool('machines.param_rows', limit('param_rows'), used.params),
    pool('machines.page_rows', limit('page_rows'), 0),
    ...heapCapacity(device.id, 3 * 1024 * KiB + used.arena),
  ];
  const at = (id: string) => caps.find((p) => p.name === poolHash(id.split('.')[1]!))!;
  if (mem === 'split') at('core.arena').largest = 90 * KiB;
  if (mem === 'over') at('core.dsp_area').used += 80 * KiB;
  await new Promise((r) => setTimeout(r, 120));
  return {
    port: `${device.id}-${stockFirmware(device)?.version ?? ''}`,
    bars: buildBars(caps, names, known),
    loaded: names.length,
    warning: memoryWarning(HEALTH_FLAGS[query.get('health') ?? ''] ?? null),
  };
}
