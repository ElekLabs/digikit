// patchkit.wasm against the patchkit command line without a firmware image: what it embeds, the SHARC+ objects it builds and the .dkmod it
// reads. The patches of the stock images are patchkit.stock.test.ts.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { portConcern, portIds } from '@digi/devices/ports';
import { dirname, join } from 'node:path';
import { test, vi } from 'vitest';
import { builtWasm, patchkit, root, workDir } from './support/patchkit-env.ts';
import { load } from './support/pk-exports.ts';

const wasmPath = builtWasm('patchkit.wasm');

// Most tests here run the patchkit command line with execFileSync (two full patches per image for core/fx).
// Vitest checks the limit only after a synchronous call returns, so the project's 120 s limit failed a correct
// test that took 408 s on a loaded machine. The limit fits that work.
vi.setConfig({ testTimeout: 900_000 });

test('patchkit.wasm carries the device files but no port', () => {
  const bytes = readFileSync(wasmPath);
  // The device files (devices/*.toml) are embedded whole with their [[firmware]] stock-image hashes: the site identifies a user's firmware by
  // them. The ports (patch anchors) are passed in at run time, so a hash that only a port holds must not be in the wasm.
  const deviceText = readdirSync(join(root, 'devices'))
    .filter((f) => f.endsWith('.toml'))
    .map((f) => readFileSync(join(root, 'devices', f), 'utf8'))
    .join('\n');
  const firmwareHash = /\[\[firmware\]\][^[]*?sha256 = "([0-9a-f]{64})"/g;
  for (const m of deviceText.matchAll(firmwareHash)) {
    const sha = m[1];
    assert.equal(Buffer.from(bytes).includes(Buffer.from(sha)), true, `device file hash ${sha.slice(0, 12)} missing`);
  }
  for (const f of portIds()) {
    const text = portConcern(f, 'port');
    for (const m of text.matchAll(/_sha256 = "([0-9a-f]{64})"/g)) {
      const sha = m[1];
      if (deviceText.includes(sha)) continue;
      assert.equal(Buffer.from(bytes).includes(Buffer.from(sha)), false, `${f} ${sha.slice(0, 12)} embedded`);
    }
  }
});

// The SHARC+ build runs in the page: the sources of a module as texts in, the `.dko.json` text out, the bytes `patchkit build` writes.
test('wasm and CLI build byte-identical SHARC+ objects (a machine and an effect)', async () => {
  const { x, put, text } = await load(wasmPath);
  const work = workDir('pk-wasm-sharc-');
  const modules = [
    ['tests/fixtures/modules/dyn-fx-gain', 'build/dyn-fx-gain-dsp.dko.json', 'src/dsp/dyn_fx_gain.s'],
    ['tests/fixtures/modules/sine', 'build/sine-dsp.dko.json', 'src/dsp/sine.s'],
  ];
  for (const [mod, object, source] of modules) {
    patchkit('build', join(root, mod), '--force', '--out', work);
    const expected = readFileSync(join(work, object), 'utf8');
    // the page has no directories: it passes every file the sources include, by the name they use
    const dirs = [
      join(root, mod, 'build/gen'),
      join(root, mod, 'src'),
      join(root, 'sdk/dsp/contract'),
      join(root, 'sdk'),
      dirname(join(root, mod, source)),
    ];
    const includes: Record<string, string> = {};
    const collect = (t: string) => {
      for (const m of t.matchAll(/^#include\s+"([^"]+)"[ \t]*$/gm)) {
        if (m[1] in includes) continue;
        const f = dirs.map((d) => join(d, m[1])).find((f) => existsSync(f));
        assert.ok(f, `${m[1]} not found`);
        includes[m[1]] = readFileSync(f, 'utf8');
        collect(includes[m[1]]);
      }
    };
    const src = readFileSync(join(root, mod, source), 'utf8');
    collect(src);
    const [ip, il] = put(Buffer.from(JSON.stringify({ sources: [src], includes, defines: [] })));
    assert.equal(x.pk_sharc_object(ip, il), 0, text(x.pk_err_ptr, x.pk_err_len));
    assert.equal(text(x.pk_plan_ptr, x.pk_plan_len), expected, `${mod}: wasm and native objects differ`);
    assert.equal(JSON.parse(expected).arch, 'sharc');
  }
  // a refusal is a message, not a trap
  const [bp, bl] = put(Buffer.from(JSON.stringify({ sources: ['.SECTION/PM seg_pmco;\nDM(15, I4) = I0;\n'] })));
  assert.equal(x.pk_sharc_object(bp, bl), 1);
  assert.match(text(x.pk_err_ptr, x.pk_err_len), /^selas failed:/);
});

test('pk_dkmod_read reads a package the command line exported, and refuses a damaged one', async () => {
  const work = workDir('pk-dkmod-');
  const file = join(work, 'a.dkmod');
  patchkit('dkmod', 'export', 'test/sine', '-o', file);
  const cli = JSON.parse(patchkit('dkmod', 'read', file));
  const { x, put, text } = await load(wasmPath);
  const bytes = readFileSync(file);
  const [p, l] = put(bytes);
  assert.equal(x.pk_dkmod_read(p, l), 0, text(x.pk_err_ptr, x.pk_err_len));
  assert.deepEqual(JSON.parse(text(x.pk_plan_ptr, x.pk_plan_len)), cli);
  assert.equal(cli.id, 'test/sine');
  const damaged = Buffer.from(bytes);
  damaged[Math.floor(damaged.length / 2)] ^= 0xff;
  const [dp, dl] = put(damaged);
  assert.equal(x.pk_dkmod_read(dp, dl), 1);
  assert.ok(text(x.pk_err_ptr, x.pk_err_len).length > 0);
});

test('pk_dkmod_page returns the page bundle the command line packed, and refuses a package without one', async () => {
  const work = workDir('pk-dkmod-page-');
  const page = Buffer.from('export default { api: 1 };\n');
  const pageFile = join(work, 'index.js');
  writeFileSync(pageFile, page);
  const withPage = join(work, 'with.dkmod');
  const without = join(work, 'without.dkmod');
  patchkit('dkmod', 'export', 'test/sine', '--page', pageFile, '-o', withPage);
  patchkit('dkmod', 'export', 'test/sine', '-o', without);
  const { x, put, get, text } = await load(wasmPath);
  const [p, l] = put(readFileSync(withPage));
  assert.equal(x.pk_dkmod_page(p, l), 0, text(x.pk_err_ptr, x.pk_err_len));
  assert.deepEqual(Buffer.from(get(x.pk_out_ptr, x.pk_out_len)), page);
  const [q, m] = put(readFileSync(without));
  assert.equal(x.pk_dkmod_page(q, m), 1);
  assert.match(text(x.pk_err_ptr, x.pk_err_len), /no page/);
});
