// The patch worker's core (`PatchKit`, patchkit-core.ts) over patchkit.wasm against the patchkit command line, the gallery bundle (its shape) and the shipped modules (`shipModules` packs them with the CLI).
// Skips when the wasm, a stock image or the CLI is absent. The rest of the gallery's build step is gallery.test.ts.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative, sep } from 'node:path';
import { registry } from '@digi/devices/node';
import { portIds } from '@digi/devices/ports';
import { parse } from 'smol-toml';
import { test, vi } from 'vitest';
import { isShipped, shippedDevices } from '../src/data/shipped.mjs';
import { SITE_DEVICES } from '../src/data/site-devices.mjs';
import { PatchKit } from '@digi/workbench-core/patch/patchkit-core.ts';
import {
  firmwareDir,
  haveWasmAndImages as have,
  images,
  manifestFiles,
  patchkit,
  readBytes,
  readTestBundle,
  root,
  siteModulesDir,
  wasmPath,
  workDir,
} from './support/patchkit-env.ts';

test('bundle lists the committed modules and ports', () => {
  const bundle = readTestBundle();
  assert.equal(
    bundle.modules.length,
    manifestFiles().length + manifestFiles(join(root, 'tests/fixtures/modules')).length,
  );
  assert.ok(bundle.modules.some((m: { manifest: string }) => m.manifest.includes('id = "core/fx"')));
  assert.equal(bundle.ports.length, portIds().length);
  // Module content only: no firmware blobs or out/modules oracles.
  assert.ok(!JSON.stringify(bundle).includes('out/modules'));
});

test('bundle carries the device knob models and the gallery JSON of typed modules', () => {
  const bundle = readTestBundle();
  const bundled = bundle.devices.map((t: string) => (parse(t) as { device: { short: string } }).device.short);
  for (const id of registry().ids) assert.ok(bundled.includes(id), `device ${id} is in the bundle`);
  assert.ok(bundle.devices.every((t: string) => 'modules' in parse(t)));
  const sine = bundle.modules.find((m: { manifest: string }) => m.manifest.includes('id = "test/sine"'))!;
  assert.ok(!sine.manifest.includes('[[entry]]'));
  const g = JSON.parse((sine.files as Record<string, string>)['build/gen/gallery.json']);
  assert.equal(g.module, 'test/sine');
  const m = g.machines[0];
  assert.deepEqual(Object.keys(m.devices).toSorted(), ['dn2', 'dt2']);
  assert.equal(m.devices.dt2.knobs[1].param, 'level');
  assert.equal(m.devices.dn2.knobs[1].slot, 26);
  assert.deepEqual(
    g.params.dt2.map((p: { short: string }) => p.short),
    ['LEVEL'],
  );
  for (const p of g.params.dt2 as { min: number; default: number; max: number; id: string }[])
    assert.ok(p.min <= p.default && p.default <= p.max, p.id);
});

test('the shipped modules: the index describes them, the sources hold no build output', () => {
  const out = siteModulesDir;
  const { modules } = JSON.parse(readFileSync(join(out, 'index.json'), 'utf8'));
  // what ships is the rule of isShipped over the manifests of modules/{machine,fx,tool} (a device-less module is left out)
  const expected = ['machine', 'fx', 'tool']
    .flatMap((r) => manifestFiles(join(root, 'modules', r)))
    .map((file) => ({ file, d: parse(readFileSync(file, 'utf8')) as { module: { id: string } } }))
    .filter(
      ({ file, d }) =>
        isShipped(d, relative(root, dirname(file)).split(sep).join('/')) && shippedDevices(d, SITE_DEVICES).length,
    )
    .map(({ d }) => d.module.id)
    .toSorted();
  assert.ok(expected.length > 0);
  assert.deepEqual(modules.map((m: { id: string }) => m.id).toSorted(), expected);
  for (const m of modules as {
    id: string;
    source: string[];
    devices: Record<string, { file: string; size: number; sha256: string }>;
  }[]) {
    assert.ok(m.source.includes('module.toml') && m.source.includes('README.md'), m.id);
    assert.ok(
      m.source.every((f) => /^(module\.toml|README\.md|LICENSE[^/]*|src\/|examples\/)/.test(f)),
      m.id,
    );
    for (const f of m.source) assert.ok(existsSync(join(out, 'src', m.id, f)), `${m.id}/${f}`);
    assert.ok(!existsSync(join(out, 'src', m.id, 'build')));
    for (const d of Object.values(m.devices)) {
      const bytes = readFileSync(join(out, d.file));
      assert.equal(bytes.length, d.size);
      assert.equal(createHash('sha256').update(bytes).digest('hex'), d.sha256);
    }
  }
});

test.skipIf(!have)('worker core: check and apply equal the command line (core/fx)', async () => {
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

test.skipIf(!have)(
  'the runtime set of each device file patches the stock image, byte for byte as the command line does',
  async () => {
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
  },
);

test.skipIf(!have)('worker core: a firmware of the other device, and garbage, are refused', async () => {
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

test('the site bundle (SITE_DEVICES) holds the ports and modules of the site list only; the device files stay whole', () => {
  const all = readTestBundle();
  const site = JSON.parse(readFileSync(join(siteModulesDir, 'bundle.json'), 'utf8'));
  const offered = (id: string) => (SITE_DEVICES as readonly string[]).includes(id);
  // a port folder is `ports/<device>-<version>`; the site holds the ports of the site list, as many as the folders say
  const portDirs = readdirSync(join(root, 'ports')).filter((f) => existsSync(join(root, 'ports', f, 'port.toml')));
  assert.equal(site.ports.length, portDirs.filter((f) => offered(f.split('-')[0])).length);
  // a module is for the devices of its `ports` and `[targets]`, or for every device when it names none
  const forDevices = (m: { manifest: string }) => {
    const d = parse(m.manifest) as { module: { ports?: string[] }; targets?: object };
    return [...(d.module.ports ?? []), ...Object.keys(d.targets ?? {})].map((p) => p.split('-')[0]);
  };
  const kept = all.modules.filter((m: { manifest: string }) => {
    const mine = forDevices(m);
    return mine.length === 0 || mine.some(offered);
  });
  assert.deepEqual(
    site.modules.map((m: { manifest: string }) => m.manifest).toSorted(),
    kept.map((m: { manifest: string }) => m.manifest).toSorted(),
  );
  assert.ok(site.modules.some((m: { manifest: string }) => m.manifest.includes('"core/runtime"')));
  assert.deepEqual(site.devices, all.devices);
});

// These read every module through src/data/modules.ts (about a second, several under load): here, with the other tests that do real work, not in the 5 s host project.
test('the gallery names only the devices the site offers, whatever the modules list in [targets]', async () => {
  const { modules } = await import('../src/data/modules.ts');
  const { SITE_DEVICES } = await import('../src/firmware/site-policy.ts');
  assert.ok(modules.length > 0);
  for (const m of modules) {
    for (const d of m.devices) assert.ok(SITE_DEVICES.includes(d), `${m.id} names ${d}`);
  }
});

test('adding a device to the site list is the only change the gallery needs', async () => {
  vi.resetModules();
  vi.doMock('../src/firmware/site-policy.ts', async (orig) => {
    const real = await orig<typeof import('../src/firmware/site-policy.ts')>();
    return { ...real, siteDevices: () => real.siteDevices([...real.SITE_DEVICES, 'st']) };
  });
  try {
    const { modules } = await import('../src/data/modules.ts');
    assert.ok(
      modules.some((m) => m.devices.includes('st')),
      'a module that lists the Syntakt in [targets] shows it',
    );
  } finally {
    vi.doUnmock('../src/firmware/site-policy.ts');
    vi.resetModules();
  }
});
