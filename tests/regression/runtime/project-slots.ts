import { loadWorkbenchDevices } from '@digi/workbench-core/node/workbench-devices.ts';
import { parseSlotTable } from '@digi/workbench-core/audition/project-state.ts';
import { emulatorRead } from '@digi/test-support/device';
import type { Rt } from './panel-waits.ts';

/** The slots that hold a saved project, from the firmware's own table (finding 110); empty before the firmware has made its file system object. */
async function savedSlots(rt: Rt): Promise<number[]> {
  const { device, firmware } = rt.session.options;
  const flows = loadWorkbenchDevices().devices.find((d) => d.id === device)?.projectFlow;
  const facts = flows?.[firmware];
  if (!facts) throw new Error(`${device} ${firmware} has no project flow facts`);
  const read = emulatorRead(rt.session);
  const word = await read(facts.mmcfsPointer, 4);
  const base = new DataView(word.buffer, word.byteOffset, word.byteLength).getUint32(0);
  if (base === 0) return [];
  const { slotTable: table } = facts;
  return parseSlotTable(await read(base + table.offset, table.count * table.stride), table).map(({ slot }) => slot);
}

/**
 * The firmware lists the projects `slots` as saved. After a start it reads them from the card in a background job ("Update MMC Caches", finding 07), and LOAD PROJECT takes the list
 * once, when it opens: opened too early it holds CREATE NEW alone, and YES makes an empty project.
 */
export async function projectsListed(rt: Rt, slots: readonly number[]): Promise<void> {
  await rt.ui.wait({
    state: () => savedSlots(rt),
    done: (listed: number[]) => slots.every((slot) => listed.includes(slot)),
    withinMs: 20_000,
    what: `the firmware lists the saved projects in slots ${slots.join(', ')}`,
  });
}
