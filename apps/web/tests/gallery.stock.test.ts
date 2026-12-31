// The patch worker's core (`PatchKit`, patchkit-core.ts) over patchkit.wasm against the patchkit command line on the stock images.
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';
import { test } from 'vitest';
import { PatchKit } from '@digi/workbench-core/patch/patchkit-core.ts';
import {
  builtWasm,
  firmwareDir,
  images,
  patchkit,
  readBytes,
  readTestBundle,
  requireStockImages,
  root,
  workDir,
} from './support/patchkit-env.ts';

const wasmPath = builtWasm('patchkit.wasm');
requireStockImages();

test('worker core: check and apply equal the command line (core/fx)', async () => {
  const work = workDir('gal-');
  const bundle = readTestBundle();
  const kit = await PatchKit.create(readBytes(wasmPath), JSON.stringify(bundle));
  for (const [name, path] of Object.entries(images)) {
    const fw = new Uint8Array(readFileSync(path));
    const checked = kit.check(fw);
    assert.equal(checked.device, name);
    assert.ok(checked.port?.startsWith(name));
    assert.equal(checked.modules.find((m) => m.id === 'core/fx')!.ok, true);
    const out = join(work, `${name}.syx`);
    patchkit('apply', '--firmware', path, '--modules', 'core/fx', '-o', out);
    const r = kit.apply(fw, ['core/fx']);
    assert.ok(Buffer.from(r.syx).equals(readFileSync(out)), `${name}: output differs from the CLI`);
    assert.ok(r.plan.record.modules.some((m: string) => m.split('@')[0] === 'core/fx'));
    assert.ok(r.verify.checks.length > 0);
    assert.equal(r.sha256.length, 64);
    // always from stock: an already patched image is refused with patchkit's text
    assert.throws(() => kit.apply(r.syx, ['core/fx']), /./);
  }
});

test('the runtime set of each device file patches the stock image, byte for byte as the command line does', async () => {
  const work = workDir('gal-');
  const bundle = readTestBundle();
  const kit = await PatchKit.create(readBytes(wasmPath), JSON.stringify(bundle));
  const files: Record<string, string> = { dt2: 'digitakt-ii', dn2: 'digitone-ii' };
  for (const [name, path] of Object.entries(images)) {
    const set = (
      parse(readFileSync(join(root, 'devices', `${files[name]}.toml`), 'utf8')) as {
        patch_sets: { device: string[] };
      }
    ).patch_sets.device;
    const fw = new Uint8Array(readFileSync(path));
    const checked = kit.check(fw);
    assert.ok(
      set.every((id: string) => checked.modules.find((m) => m.id === id)?.ok === true),
      `${name}: the set fits`,
    );
    const out = join(work, `${name}-runtime.syx`);
    patchkit('apply', '--firmware', path, '-o', out); // no --modules: the `device` set
    assert.ok(Buffer.from(kit.apply(fw, set).syx).equals(readFileSync(out)), `${name}: differs from the CLI`);
  }
});

test('worker core: a firmware of the other device, and garbage, are refused', async () => {
  const bundle = readTestBundle();
  const kit = await PatchKit.create(readBytes(wasmPath), JSON.stringify(bundle));
  assert.throws(() => kit.check(new Uint8Array(1000)), /./);
  const old = join(firmwareDir, 'Digitakt_II_OS1.15C.syx');
  if (existsSync(old)) {
    const c = kit.check(new Uint8Array(readFileSync(old)));
    assert.equal(c.port, null);
    assert.ok(c.modules.every((m) => !m.ok && (m.error ?? '').includes('no port')));
  }
});
