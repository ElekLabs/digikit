// patchkit.wasm and the patchkit command line apply the same modules to the same stock image and must
// produce byte-identical output (and the same plan).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registry } from '@digi/devices/node';
import { join } from 'node:path';
import { test, vi } from 'vitest';
import { builtWasm, images, patchkit, py, requireStockImages, workDir, writeBundle } from './support/patchkit-env.ts';
import { load } from './support/pk-exports.ts';

const wasmPath = builtWasm('patchkit.wasm');
requireStockImages();

// Most tests here run the patchkit command line with execFileSync (two full patches per image for core/fx).
// Vitest checks the limit only after a synchronous call returns, so the project's 120 s limit failed a correct
// test that took 408 s on a loaded machine. The limit fits that work.
vi.setConfig({ testTimeout: 900_000 });

/** A number of a device: its `[limits]` and its effect places, as the device registry joins them. */
function limit(dev: 'dt2' | 'dn2', key: string): number {
  const { limits } = registry().get(dev);
  assert.ok(Object.hasOwn(limits, key), `${dev}: no limit ${key}`);
  return limits[key];
}

type Registry = {
  name: string;
  entries: { id: string; index: number; module: string }[];
  gaps?: number[];
  count?: number;
};

test('wasm and CLI produce byte-identical output for core/fx', async () => {
  const work = workDir('pk-wasm-');
  const bundle = readFileSync(writeBundle(work));
  const { x, put, get, text } = await load(wasmPath);
  for (const [name, path] of Object.entries(images)) {
    const fw = readFileSync(path);
    const out = join(work, `${name}.syx`);
    const plan = join(work, `${name}.plan.json`);
    patchkit('apply', '--firmware', path, '--modules', 'core/fx', '-o', out, '--plan', plan);
    const [fp, fl] = put(fw);
    const [bp, bl] = put(bundle);
    const [ip, il] = put(Buffer.from('core/fx'));
    const rc = x.pk_apply(fp, fl, bp, bl, ip, il);
    assert.equal(rc, 0, text(x.pk_err_ptr, x.pk_err_len));
    const wasmOut = Buffer.from(get(x.pk_out_ptr, x.pk_out_len));
    const cliOut = readFileSync(out);
    assert.equal(wasmOut.length, cliOut.length, `${name}: length`);
    assert.ok(wasmOut.equals(cliOut), `${name}: wasm and CLI output differ`);
    assert.equal(text(x.pk_plan_ptr, x.pk_plan_len), readFileSync(plan, 'utf8'), `${name}: plan.json differs`);
    // the page can verify what it made
    const [op, ol] = put(wasmOut);
    const [fbp, fbl] = put(fw);
    assert.equal(x.pk_verify(op, ol, bp, bl, fbp, fbl), 0, text(x.pk_err_ptr, x.pk_err_len));
    const report = JSON.parse(text(x.pk_plan_ptr, x.pk_plan_len)) as {
      device: string;
      record: { modules: string[] };
    };
    assert.equal(report.device, name);
    assert.ok(report.record.modules.some((m: string) => m.startsWith('core/fx@')));
  }
});

test('wasm and CLI produce byte-identical output for core/rows and core/rows on each device', async () => {
  const work = workDir('pk-wasm-');
  const bundle = readFileSync(writeBundle(work));
  const { x, put, get, text } = await load(wasmPath);
  const mods = 'core/rows,core/rows';
  for (const dev of ['dt2', 'dn2'] as const) {
    const out = join(work, `${dev}-machines.syx`);
    const plan = join(work, `${dev}-machines.plan.json`);
    patchkit('apply', '--firmware', images[dev], '--modules', mods, '-o', out, '--plan', plan);
    const [fp, fl] = put(readFileSync(images[dev]));
    const [bp, bl] = put(bundle);
    const [ip, il] = put(Buffer.from(mods));
    assert.equal(x.pk_apply(fp, fl, bp, bl, ip, il), 0, text(x.pk_err_ptr, x.pk_err_len));
    assert.ok(
      Buffer.from(get(x.pk_out_ptr, x.pk_out_len)).equals(readFileSync(out)),
      `${dev}: wasm and CLI output differ`,
    );
    const wasmPlan = text(x.pk_plan_ptr, x.pk_plan_len);
    assert.equal(wasmPlan, readFileSync(plan, 'utf8'), `${dev}: plan.json differs`);
    // core/rows reserves the run-time rows (RC4-4: the machine rows dyn<N>, the parameter blocks dp, fp and fs) and no other module adds rows at patch time
    const { registries } = JSON.parse(wasmPlan) as { registries: Registry[] };
    for (const name of ['machines', 'params']) {
      const entries = registries.find((r) => r.name === name)?.entries ?? [];
      assert.ok(entries.length > 0, `${dev}: ${name} has the reserved run-time rows`);
      for (const e of entries) {
        assert.equal(e.module.split('@')[0], 'core/rows', `${dev}: ${name} row ${e.id} comes from core/rows`);
      }
    }
  }
});

test('wasm adds core/rows and core/rows as requirements of core/rows like the CLI and the plan reserves the run-time rows', async () => {
  const work = workDir('pk-wasm-');
  const { x, put, get, text } = await load(wasmPath);
  const [bp, bl] = put(readFileSync(writeBundle(work)));
  // the first parameter code and the stock machine count differ by device (firmware facts); the run-time machine types start at 16 on both
  const want = {
    dt2: { stockMachines: 7, firstParam: 275 },
    dn2: { stockMachines: 5, firstParam: 321 },
  } as const;
  const firstType = 16;
  for (const dev of ['dt2', 'dn2'] as const) {
    const out = join(work, `${dev}-dynreg.syx`);
    const plan = join(work, `${dev}-dynreg.plan.json`);
    // the CLI prints what it added
    const said = patchkit('apply', '--firmware', images[dev], '--modules', 'core/rows', '-o', out, '--plan', plan);
    // core/rows is the one module that reserves the rows: only the expansion it needs is added
    assert.match(said, /applied core\/expansion@[\d.]+, core\/rows@[\d.]+ to /);
    const [fp, fl] = put(readFileSync(images[dev]));
    const [ip, il] = put(Buffer.from('core/rows'));
    assert.equal(x.pk_apply(fp, fl, bp, bl, ip, il), 0, text(x.pk_err_ptr, x.pk_err_len));
    assert.ok(
      Buffer.from(get(x.pk_out_ptr, x.pk_out_len)).equals(readFileSync(out)),
      `${dev}: wasm and CLI output differ`,
    );
    const wasmPlan = text(x.pk_plan_ptr, x.pk_plan_len);
    assert.equal(wasmPlan, readFileSync(plan, 'utf8'), `${dev}: plan.json differs`);
    const { registries } = JSON.parse(wasmPlan) as { registries: Registry[] };
    const find = (name: string) => registries.find((r) => r.name === name)!;
    const machines = find('machines');
    assert.deepEqual(
      machines.entries.map((e) => [e.id, e.index]),
      Array.from({ length: limit(dev, 'machine_rows') }, (_, i) => [`dyn${firstType + i}`, firstType + i]),
      `${dev}: the reserved run-time machine rows`,
    );
    // the rows between the stock types and the first run-time type, then the machine_type_rows that no voice row backs yet
    const range = (from: number, to: number) => Array.from({ length: to - from }, (_, i) => from + i);
    assert.deepEqual(
      machines.gaps,
      [
        ...range(want[dev].stockMachines, firstType),
        ...range(firstType + limit(dev, 'machine_rows'), firstType + limit(dev, 'machine_type_rows')),
      ],
      `${dev}: the rows between the stock and the run-time types and after them`,
    );
    // the gap rows (`gp1`, `gp2`: what a free row of the machine block and of the effect and send blocks is) come after the blocks
    const all = find('params').entries;
    const params = all.filter((e) => !e.id.startsWith('gp'));
    assert.deepEqual(
      all.filter((e) => e.id.startsWith('gp')).map((e) => e.id),
      ['gp1', 'gp2'],
      `${dev}: the two gap rows of the parameter table`,
    );
    // the three blocks of the device file: param_rows, fx_slots times 8 (`per`), send_rows
    const paramRows = limit(dev, 'param_rows') + limit(dev, 'fx_slots') * 8 + limit(dev, 'send_rows');
    assert.equal(params.length, paramRows, `${dev}: reserved parameter rows (three blocks)`);
    assert.deepEqual(
      [params[0].id, params[0].index],
      ['dp0', want[dev].firstParam],
      `${dev}: first reserved parameter code`,
    );
    // the page rows of the device file, then the gap row `gpg` (what a free page row is) where the device has page rows
    const pages = registries.find((r) => r.name === 'pages')?.entries ?? [];
    assert.equal(pages.filter((e) => e.id !== 'gpg').length, limit(dev, 'page_rows'), `${dev}: reserved page rows`);
  }
});

test('wasm and CLI produce byte-identical output for the primitives (registry, section, hook)', async () => {
  const work = workDir('pk-wasm-');
  const bundle = readFileSync(writeBundle(work));
  const { x, put, get, text } = await load(wasmPath);
  const out = join(work, 'dt2-rd.syx');
  const plan = join(work, 'dt2-rd.plan.json');
  patchkit('apply', '--firmware', images.dt2, '--modules', 'test/registry-demo', '-o', out, '--plan', plan);
  const [fp, fl] = put(readFileSync(images.dt2));
  const [bp, bl] = put(bundle);
  const [ip, il] = put(Buffer.from('test/registry-demo'));
  assert.equal(x.pk_apply(fp, fl, bp, bl, ip, il), 0, text(x.pk_err_ptr, x.pk_err_len));
  assert.ok(Buffer.from(get(x.pk_out_ptr, x.pk_out_len)).equals(readFileSync(out)), 'wasm and CLI output differ');
  const wasmPlan = text(x.pk_plan_ptr, x.pk_plan_len);
  assert.equal(wasmPlan, readFileSync(plan, 'utf8'), 'plan.json differs');
  const j = JSON.parse(wasmPlan) as {
    registries: { count: number }[];
    sections: { appended_rows: number }[];
    hooks: { displaced: string }[];
  };
  assert.equal(j.registries[0].count, 2);
  assert.equal(j.sections[0].appended_rows, 2);
  assert.equal(j.hooks[0].displaced, 'run');
  // the demo is Digitakt only: its anchor does not exist on the Digitone II
  const [dp, dl] = put(readFileSync(images.dn2));
  assert.equal(x.pk_apply(dp, dl, bp, bl, ip, il), 0, text(x.pk_err_ptr, x.pk_err_len));
  assert.equal((JSON.parse(text(x.pk_plan_ptr, x.pk_plan_len)) as { hooks?: unknown }).hooks, undefined);
});

test('wasm adds the requirements of the selection like the CLI', async () => {
  const work = workDir('pk-wasm-');
  const { x, put, get, text } = await load(wasmPath);
  const [bp, bl] = put(readFileSync(writeBundle(work)));
  for (const [dev, mod] of [
    ['dt2', 'core/dynfx'],
    ['dn2', 'core/dynfx'],
  ] as const) {
    const out = join(work, `${dev}-machine-only.syx`);
    // the CLI prints what it added
    const said = patchkit('apply', '--firmware', images[dev], '--modules', mod, '-o', out);
    assert.match(said, /added by requires: .*core\/fx/);
    const [fp, fl] = put(readFileSync(images[dev]));
    const [ip, il] = put(Buffer.from(mod));
    assert.equal(x.pk_apply(fp, fl, bp, bl, ip, il), 0, text(x.pk_err_ptr, x.pk_err_len));
    assert.ok(
      Buffer.from(get(x.pk_out_ptr, x.pk_out_len)).equals(readFileSync(out)),
      `${dev}: wasm and CLI output differ`,
    );
  }
  // a missing module is refused with the same words
  const [fp, fl] = put(readFileSync(images.dt2));
  const [ip, il] = put(Buffer.from('machines/nope'));
  assert.equal(x.pk_apply(fp, fl, bp, bl, ip, il), 1);
  assert.match(text(x.pk_err_ptr, x.pk_err_len), /unknown module machines\/nope/);
});

test('wasm refuses what the CLI refuses', async () => {
  const work = workDir('pk-wasm-');
  // the DN2-only oracle holds a firmware word, so it is generated, into this test's own folder: the bundle holds the oracle and no module that another run left in out/modules
  const oracles = join(work, 'oracles');
  py('tools.patchkit.pk_oracle_dn2_half', oracles);
  const bundlePath = writeBundle(work, [oracles]);
  const { x, put, text } = await load(wasmPath);
  const [fp, fl] = put(readFileSync(images.dt2));
  const [bp, bl] = put(readFileSync(bundlePath));
  const [ip, il] = put(Buffer.from('oracle/dn2-master-half'));
  assert.equal(x.pk_apply(fp, fl, bp, bl, ip, il), 1);
  assert.match(text(x.pk_err_ptr, x.pk_err_len), /not compatible/);
});
