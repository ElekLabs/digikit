import type { Device } from '@digi/test-support';
import { storeList } from '@digi/test-support/card/card-store';
import { cardStore } from '@digi/test-support/emulator/device-data';
import { expect } from 'vitest';

/** The pass check of a recorded report. */
export function expectSafetyReport(report: { pass: boolean }) {
  expect(report.pass, 'every emulator and exported overlay meets the write-safety policy').toBe(true);
}

/** The card sectors of the files that the cards' stores hold. */
export async function fileSectors(cards: readonly string[], device: Device): Promise<Set<number>> {
  const { first } = cardStore(device);
  const sectors = new Set<number>();
  for (const card of cards)
    for (const entry of (await storeList(card, device)).entries)
      if (!entry.dir && entry.firstSector)
        for (let at = 0; at * 512 < entry.size; at++) sectors.add(first + entry.firstSector + at);
  return sectors;
}

/** The pass check of a run that saves a project: the service adds the project's file to the module store (with its header and directory), in free space. So no
 * store write may hit a sector of a file that the case's card held; every other rule of the report holds. */
export function expectProjectSaveReport(
  report: {
    write_events: number;
    flush_hits: number;
    overlays: readonly { path: string; invalid_low: number[]; invalid_store: number[] }[];
  },
  held: ReadonlySet<number>,
) {
  expect(report.write_events, 'write-watch on cf.expansion over every boot: no stray write').toBe(0);
  expect(report.flush_hits, 'flush check over every boot: no hit').toBe(0);
  expect(held.size, 'the cards hold files').toBeGreaterThan(0);
  for (const card of report.overlays) {
    expect(card.invalid_low, `card writes of ${card.path} outside the module store`).toEqual([]);
    expect(
      card.invalid_store.filter((sector) => held.has(sector)),
      `card writes of ${card.path} into a file the card held`,
    ).toEqual([]);
  }
}
