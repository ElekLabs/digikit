import { word } from '@digi/test-support';
import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { patchkit } from '@digi/regression/runtime/patchkit.ts';
import { systemPackagePlacedBytes } from '@digi/regression/runtime/system-package.ts';
import { memoryLayout, liveHeapRange, liveMemory } from '@digi/regression/runtime/memory-cell.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { expectRuntimeUi } from '@digi/regression/runtime/ready.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the firmware's heap allocator is initialised at the claim hook and answers the runtime's one request with a block that lies in its heap range: shown on every device; the claim's logic and the guard layout are unit tests (memory), the package at the claimed base an assembly test; the same boot shows the platform's identity words, a USB MIDI reply and the runtime's UI hook reached (the contract rows only a real platform answers)",
  devices: { where: 'patch_sets.emulator', contains: 'core/health' },
  dsp: 'zero',
  sources: ['runtime/core/tests/platform/contract.toml'],
  plusdrive: true,
});

/**
 * The runtime's memory on every device: the boot's claim is served by the firmware's heap.
 * What only the firmware shows is that its allocator answers at the hook with a block that lies in its heap range. The claim's logic (one request, zeroing, alignment, refusal,
 * the layout of the guards) is a unit test of `memory`, the package at the claimed base an assembly test of stage 1, the reader of the cell a host test.
 *
 * The source is read from `DKRT_MEM`: the ARENA and PACKAGE blocks are not empty and lie inside the heap range that the allocator's descriptor gives, no static of the runtime lies in
 * them, and the guards of each block are whole. The two blocks are separate claims (the arena at boot, the package when stage 1 has read
 * its header), so they need not be adjacent; the PACKAGE block is the package's own need rounded up to 16, not a build constant.
 *
 * The same boot shows the platform contract rows that only a real platform answers (`contract.toml` beside the platform tests; the host side of each row is a
 * `FakePlatform` test, `fake_platform.rs`): `identity` (the device object's words are the device file's id, name and capabilities), `midi_out` (a reply reaches the
 * host over USB MIDI) and `anchors` (the runtime reached its UI hook, so every anchor it links resolved). The numbers that a device file owns are read from it.
 */

const IDENTITY = ['dkrt_device_id', 'dkrt_device_name', 'dkrt_samples_in_store', 'dkrt_sample_path_max'];

cardRigs(
  'runtime memory from the firmware heap and the platform identity',
  {
    dsp: 'zero',
    roots: RT,
    patchExec: patchkit,
    symbols: [...CARD_SYMBOLS, 'DKRT_BOOT', 'DKRT_MEM', ...IDENTITY],
    initial: () => ({}),
  },
  (h) => {
    test('the ARENA and PACKAGE blocks lie in the firmware heap, no static reserve is linked and the guards are whole', async () => {
      const rt = await h.load('heap-claim', { modules: [], selection: [] });
      const { session } = rt;
      const memory = await liveMemory(session, h.plan);
      const [lo, hi] = await liveHeapRange(session, h.device, FIRMWARE[h.device]);

      for (const [name, base, len] of [
        ['ARENA', memory.arenaBase, memory.arenaLen],
        ['PACKAGE', memory.packageBase, memory.packageLen],
      ] as const) {
        expect(len, `${name} is not empty`).toBeGreaterThan(0);
        expect(base, `${name} starts in the heap`).toBeGreaterThanOrEqual(lo);
        expect(base + len, `${name} ends in the heap`).toBeLessThanOrEqual(hi);
      }
      expect(memory.packageLen, 'PACKAGE is the package\'s own need, rounded up to 16').toBe((systemPackagePlacedBytes() + 15) & ~15);
      const statics = Object.entries(h.plan.symbols).filter(
        ([k, a]) =>
          k.startsWith('core/runtime@') &&
          ((a >= memory.arenaBase && a < memory.arenaBase + memory.arenaLen) ||
            (a >= memory.packageBase && a < memory.packageBase + memory.packageLen)),
      );
      expect(statics, 'no static of the runtime lies in the claimed blocks: their source is the heap').toEqual([]);
      // the guards of both blocks are whole: one cache line of "memH" before and "memT" after each
      const { guard_bytes } = memoryLayout();
      for (const [name, base, len] of [
        ['ARENA', memory.arenaBase, memory.arenaLen],
        ['PACKAGE', memory.packageBase, memory.packageLen],
      ] as const) {
        for (let i = 0; i < guard_bytes; i += 4) {
          expect(await word(session, base - guard_bytes + i), `${name} head guard word ${i / 4}`).toBe(0x6d656d48);
          expect(await word(session, base + len + i), `${name} tail guard word ${i / 4}`).toBe(0x6d656d54);
        }
      }
      expect(Object.keys(h.plan.symbols).filter((k) => /DKRT_(ARENA|PKG)\b/.test(k)), 'the static reserve is absent').toEqual([]);
      expect(memory.broken, 'no guard is broken after the boot').toBe(0);
      await session.expectNoFault('boot with the claim from the heap');
    }, 300_000);

    test('the platform answers its identity words and MIDI output, and the runtime reached its UI hook', async () => {
      const rt = await h.load('platform-identity', { modules: [], selection: [] });
      const { session } = rt;
      await expectRuntimeUi(session, h.plan, liveArtifacts(session, 'runtime-ready'), { paused: true }); // anchors: the runtime links every anchor it needs, and its UI hook ran
      const file = deviceProfile(h.device);
      const read = (name: string) => word(session, planSymbol(h.plan, name));
      expect(await read('dkrt_device_id'), 'device id').toBe(file.digikit.id);
      const nameWord = file.digikit.name.split('').reduce((a, c) => (a << 8) | c.charCodeAt(0), 0) << (8 * (4 - file.digikit.name.length));
      expect(await read('dkrt_device_name'), 'device name, NUL padded').toBe(nameWord >>> 0);
      expect(await read('dkrt_samples_in_store'), 'samples live in the store exactly when the card capability is "slots"').toBe(
        file.capabilities.card === 'slots' ? 1 : 0,
      );
      expect(await read('dkrt_sample_path_max'), 'sample path limit').toBe(file.digikit.sample_path_max);
      const info = await h.usb(rt, (dk) => dk.info());
      expect(info.protocol, 'a reply came back over USB MIDI').toBeGreaterThan(0);
      expect(info.safe_mode, 'a clean boot').toBe(false);
    }, 300_000);
  },
);
