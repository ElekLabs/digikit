// The system package on every test card: installed at the store path stage 1 reads, and part of the card key, so a changed package gives new cards (and new boot snapshots).
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterAll, expect, test } from 'vitest';

import { cardKey } from '../runtime/card-cache.ts';
import { selectDevices } from '../runtime/devices.ts';
import { installSystemPackage, SYSTEM_PACKAGE_STORE_PATH, systemPackageFile } from '../runtime/system-package.ts';

// the test's own repository root: the functions take it, so the real dist/ is never touched
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'syspkg-'));
const device = selectDevices()[0]!;

// what `toolIdentity` reads: the profile trees and the plusdrive binary
for (const tree of ['devices', 'ports']) fs.mkdirSync(path.join(dir, tree), { recursive: true });
fs.mkdirSync(path.join(dir, 'dist/plusdrive'), { recursive: true });
fs.writeFileSync(path.join(dir, 'dist/plusdrive/plusdrive'), 'plusdrive');
afterAll(() => fs.rmSync(dir, { recursive: true, force: true }));

const writePackage = (bytes: string) => {
  fs.mkdirSync(path.dirname(systemPackageFile(dir)), { recursive: true });
  fs.writeFileSync(systemPackageFile(dir), bytes);
};

test('a missing package is an error that names the Nx target, and no card key stands for it', () => {
  fs.rmSync(path.dirname(systemPackageFile(dir)), { recursive: true, force: true });
  expect(() => installSystemPackage(path.join(dir, 'seed'), dir)).toThrow('nx run core/runtime:package');
  expect(cardKey(device, { a: 1 }, dir)).toMatch(/^[0-9a-f]{32}$/);
});

test('the package goes to its store path below the card folder digikit/', () => {
  writePackage('package one');
  const seed = path.join(dir, 'seed-one');
  installSystemPackage(seed, dir);
  expect(fs.readFileSync(path.join(seed, 'digikit', SYSTEM_PACKAGE_STORE_PATH), 'utf8')).toBe('package one');
});

test('the card key follows the package bytes and nothing else about the file', () => {
  writePackage('package one');
  const one = cardKey(device, { a: 1 }, dir);
  expect(cardKey(device, { a: 1 }, dir), 'the same package gives the same key').toBe(one);
  writePackage('package two');
  expect(cardKey(device, { a: 1 }, dir), 'a changed package gives a new key').not.toBe(one);
  writePackage('package one');
  expect(cardKey(device, { a: 1 }, dir), 'and the old bytes the old key').toBe(one);
});
