// patchkit.wasm's flash entry (`pk_prepare`) and the `patchkit-tools flash` command line make the same image: byte for byte the file `--save`
// writes, for a patch and for a restore, on both devices. The summary carries the checks and the message boundaries.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'vitest';
import { PatchKit } from '@digi/workbench-core/patch/patchkit-core.ts';
import {
  builtWasm,
  images,
  patchkitTools,
  readBytes,
  requireStockImages,
  workDir,
  writeBundle,
} from './support/patchkit-env.ts';

const wasmPath = builtWasm('patchkit.wasm');
requireStockImages();

test('pk_prepare and `patchkit-tools flash --save` make the same image, for a patch and a restore', async () => {
  const work = workDir('pk-flash-');
  const bundlePath = writeBundle(work);
  const kit = await PatchKit.create(readBytes(wasmPath), readBytes(bundlePath));
  for (const [name, path] of Object.entries(images)) {
    const stock = readFileSync(path);
    for (const restore of [false, true]) {
      const out = join(work, `${name}${restore ? '-restore' : ''}.syx`);
      patchkitTools('flash', path, '--dry-run', '--save', out, ...(restore ? ['--restore'] : []));
      const cli = readFileSync(out);
      const p = kit.prepare(new Uint8Array(stock), restore);
      assert.equal(
        Buffer.compare(Buffer.from(p.image), cli),
        0,
        `${name} ${restore ? 'restore' : 'patch'}: wasm image equals the CLI's`,
      );
      assert.equal(p.ok, true, JSON.stringify(p.checks.filter((c) => !c.ok)));
      assert.equal(p.device, name);
      assert.equal(p.restore, restore);
      assert.equal(p.paceMs, 2);
      // every check of the CLI is there, including the DSP scan
      const names = p.checks.map((c) => c.name);
      assert.ok(names.includes('DSP scan') && names.includes('round trip'), names.join());
      assert.equal(names.includes('image id'), !restore);
      assert.equal(p.imageId !== null, !restore);
      assert.equal(p.runtime !== null, !restore);
      // the messages tile the image: a 16-byte header, 128-byte data messages, a 16-byte footer
      assert.equal(p.ends.at(-1), p.image.length);
      assert.equal(p.ends[0], 16);
      assert.ok(p.ends.slice(1, -1).every((e, i) => e - (p.ends[i] ?? 0) === 128));
      assert.equal(p.ends.at(-1)! - p.ends.at(-2)!, 16);
      assert.equal(p.shaImage.length, 64);
      if (restore) assert.equal(Buffer.compare(Buffer.from(p.image), stock), 0, 'a restore sends the stock file');
    }
  }
});

test('a patched file is refused as a stock file, with a message', async () => {
  const work = workDir('pk-flash-');
  const bundlePath = writeBundle(work);
  const kit = await PatchKit.create(readBytes(wasmPath), readBytes(bundlePath));
  const stock = readBytes(images.dn2);
  const patched = kit.prepare(stock, false).image;
  assert.throws(() => kit.prepare(patched, false), /patched image; give the stock file/);
  assert.throws(() => kit.prepare(new Uint8Array(100), false), /./);
});
