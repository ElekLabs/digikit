import { expect, test } from 'vitest';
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
