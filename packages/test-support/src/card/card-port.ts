import fs from 'node:fs';
import { nameHash, PORT_NAME, readNeeds, type Need } from '@digi/workbench-core/modules/services.ts';
import { nodeHeaderReader } from '../module-path.ts';

/** True when one of the needs is a hard need of the firmware port file (a service that names the firmware by imports or hooks, docs/plans/port-file.md). */
export function needsPortFile(serviceNeeds: readonly (readonly Need[])[]): boolean {
  return serviceNeeds.some((needs) => needs.some((n) => n.hard && n.hash32 === nameHash(PORT_NAME)));
}

/** Whether a card with these service files (`serviceEntries`) carries the port file of the device's firmware: the one rule of the seeded card and of the assertion on it. */
export function cardNeedsPortFile(services: readonly { file: string }[]): boolean {
  const reader = nodeHeaderReader();
  return needsPortFile(services.map((s) => readNeeds(reader, new Uint8Array(fs.readFileSync(s.file)))));
}
