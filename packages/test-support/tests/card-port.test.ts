import { describe, expect, it } from 'vitest';
import { nameHash, PORT_NAME, type Need } from '@digi/workbench-core/modules/services.ts';
import { needsPortFile } from '../src/card/card-port.ts';

const need = (name: string, hard: boolean): Need => ({ kind: 'service', hash32: nameHash(name), minVersion: 0, hard });

describe('needsPortFile', () => {
  it('is true when a service has a hard need of the port', () => {
    expect(needsPortFile([[need('shortcuts', true)], [need(PORT_NAME, true)]])).toBe(true);
  });
  it('is false for services without a hard port need', () => {
    expect(needsPortFile([[need('shortcuts', true), need(PORT_NAME, false)]])).toBe(false);
  });
  it('is false for no services', () => {
    expect(needsPortFile([])).toBe(false);
  });
});
