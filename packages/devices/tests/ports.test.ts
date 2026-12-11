import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import type { Registry } from '../src/parse.ts';
import { acceptancePortFiles } from '../src/ports-node.ts';
import { PortFileError, concernText, portText } from '../src/ports.ts';

const head = '[port]\nversion = "1"\n';
const anchor = (n: string) => `[[anchor]]\nname = "${n}"\naddr = 1\n`;

test('a required concern file that is absent is an error naming the port and the file; optional gives undefined', () => {
  const files = { 'port.toml': head, 'usb.toml': anchor('cf.usb.value.a') };
  expect(concernText('dev-1', files, 'usb')).toContain('cf.usb.value.a');
  expect(() => concernText('dev-1', files, 'dsp/fx')).toThrow('port dev-1: dsp/fx.toml is missing');
  expect(concernText('dev-1', files, 'dsp/fx', true)).toBeUndefined();
});

test('the same anchor in two files of one port is an error naming both files', () => {
  const files = { 'port.toml': head, 'usb.toml': anchor('cf.usb.value.a'), 'main.toml': anchor('cf.usb.value.a') };
  expect(() => portText('dev-1', files)).toThrow(PortFileError);
  expect(() => portText('dev-1', files)).toThrow(/anchor `cf.usb.value.a` is declared in main.toml and in usb.toml/);
  expect(portText('dev-1', { ...files, 'main.toml': anchor('cf.main') })).toContain('cf.main');
});

// Two devices with an acceptance cell, one without: the files each takes are those of its acceptance port.
const root = mkdtempSync(join(tmpdir(), 'acceptance-ports-'));
for (const folder of ['aa1-1.0', 'bb2-2.0', 'cc3-3.0']) {
  mkdirSync(join(root, 'ports', folder), { recursive: true });
  writeFileSync(join(root, 'ports', folder, 'port.toml'), '');
}
const device = (id: string, version: string, acceptance: boolean) => ({
  id,
  acceptance: acceptance ? { firmware: version } : undefined,
  firmware: [{ version }],
});
const registry = {
  devices: [device('aa1', '1.0', true), device('bb2', '2.0', true), device('cc3', '3.0', false)],
} as unknown as Registry;

test('no device gives every acceptance port; a device only its own; a device without acceptance none', () => {
  expect(acceptancePortFiles(registry, root)).toEqual(['ports/aa1-1.0/port.toml', 'ports/bb2-2.0/port.toml']);
  expect(acceptancePortFiles(registry, root, 'bb2')).toEqual(['ports/bb2-2.0/port.toml']);
  expect(acceptancePortFiles(registry, root, 'cc3')).toEqual([]);
  expect(acceptancePortFiles(registry, root, 'no-such-device')).toEqual([]);
});
