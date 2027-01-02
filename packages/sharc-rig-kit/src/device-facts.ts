/**
 * The device facts of the rig kit: the only reader of `devices/*.toml` in it. `factsOf` is the projection of a device file to the fields
 * the kit uses, so a field that the kit needs is added here or the kit does not see it.
 *
 *   node packages/sharc-rig-kit/src/device-facts.ts OUTFILE
 *
 * writes the facts of every device file. The Nx rig targets depend on that task, take the file as an input and name it in
 * `DIGI_DEVICE_FACTS`, so their keys move only when a fact moves. Without the variable the facts come from `devices/` directly.
 */
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';

export interface DeviceFacts {
  /** `[device] short` */
  short: string;
  /** `[board] dsp_blocks_per_second` */
  blocksPerSecond: number | null;
  /** `[modules.frame]` */
  frame: { base: number; stride: number; group: number; gap: number; mirrorBase: number } | null;
  /** `[adapter.machine]`: where the stock tune knob and the parameter words of a machine sit */
  adapterMachine: { tune_slot?: number; param_slots: number[] } | null;
  /** `fx_slots` of `chain-numbers.toml`, of a device that runs digikit and has the store */
  fxSlots: number | null;
}

/** The tables of a device file that the projection reads. */
interface DeviceFile {
  device?: { short: string };
  board?: { dsp_blocks_per_second?: number };
  modules?: { frame?: { base: number; stride: number; group?: number; gap?: number; mirror_base?: number } };
  adapter?: { machine?: { tune_slot?: number; param_slots: number[] } };
  digikit?: object;
  card?: { store?: unknown };
}

/** `devices/chain-numbers.toml`, generated from the chain files: the effect places of each device file, by its stem. */
type ChainNumbers = Partial<Record<string, { fx_slots: number }>>;

function factsOf(t: DeviceFile, chain: ChainNumbers[string], short: string): DeviceFacts {
  const frame = t.modules?.frame;
  const machine = t.adapter?.machine;
  return {
    short,
    blocksPerSecond: t.board?.dsp_blocks_per_second ?? null,
    frame: frame
      ? {
          base: frame.base,
          stride: frame.stride,
          group: frame.group ?? 0,
          gap: frame.gap ?? 0,
          mirrorBase: frame.mirror_base ?? 0,
        }
      : null,
    adapterMachine: machine ? { tune_slot: machine.tune_slot, param_slots: machine.param_slots } : null,
    fxSlots: t.digikit && t.card?.store ? Number(chain?.fx_slots) : null,
  };
}

const fromDeviceFiles = (root: string): DeviceFacts[] => {
  const dir = path.join(root, 'devices');
  const read = (n: string): unknown => parse(readFileSync(path.join(dir, n), 'utf8'));
  const numbers = read('chain-numbers.toml') as ChainNumbers;
  return readdirSync(dir)
    .filter((n) => n.endsWith('.toml'))
    .toSorted()
    .flatMap((n) => {
      const t = read(n) as DeviceFile;
      return t.device ? [factsOf(t, numbers[n.replace(/\.toml$/, '')], t.device.short)] : [];
    });
};

const loaded = new Map<string, DeviceFacts[]>();

/** The facts of every device of the checkout at `root`: the file `DIGI_DEVICE_FACTS` names (from `root`), else its device files. */
export function deviceFacts(root: string): DeviceFacts[] {
  const file = process.env.DIGI_DEVICE_FACTS;
  const from = file ? path.resolve(root, file) : root;
  let facts = loaded.get(from);
  if (!facts)
    loaded.set(
      from,
      (facts = file ? (JSON.parse(readFileSync(from, 'utf8')) as DeviceFacts[]) : fromDeviceFiles(root)),
    );
  return facts;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const out = process.argv[2];
  if (!out) throw new Error('usage: device-facts.ts OUTFILE');
  mkdirSync(path.dirname(path.resolve(out)), { recursive: true });
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
  writeFileSync(out, `${JSON.stringify(fromDeviceFiles(root), null, 2)}\n`);
}
