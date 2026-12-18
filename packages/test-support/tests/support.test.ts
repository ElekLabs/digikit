import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { registry } from '@digi/devices/node';
import { test, vi } from 'vitest';
import {
  button,
  encoder,
  firmwareDir,
  golden,
  repoRoot,
  resolveInputs,
  validateRuntimeInputs,
  coupledEnv,
  acksCodeChannel,
  emptyBaselineCoupled,
  dspRpcRefused,
  dspOnDevice,
  resolveDsp,
} from '../src/index.ts';
import { Session } from '../src/device/index.ts';

test('on a peer-CPU device only cold reads PCM; link and zero refuse the peer reads and the DSP memory reads of the SHARC link', () => {
  for (const dsp of ['link', 'zero'] as const) {
    for (const method of ['pcm.tap', 'pcm.take', 'dsp.peek', 'dsp.peek_word', 'audio.status'])
      assert.ok(dspRpcRefused(method, dsp, true), `${method} on ${dsp}`);
  }
  assert.ok(!dspRpcRefused('pcm.tap', 'cold', true));
  assert.ok(dspRpcRefused('pcm.take', 'cold', true));
  assert.ok(!dspRpcRefused('status', 'link', true));
  // a SHARC device's link answers the words the ColdFire wrote
  assert.ok(!dspRpcRefused('dsp.peek', 'link', false) && dspRpcRefused('pcm.tap', 'link', false));
});

test('link counts as coupled for an empty start; its baseline has no audio, sharc has', () => {
  assert.deepEqual(
    (['cold', 'zero', 'link', 'sharc'] as const).map((dsp) => acksCodeChannel(dsp, false)),
    [false, false, true, true],
  );
  assert.ok(emptyBaselineCoupled('link', { dsp: 'link', audio: null }));
  assert.ok(!emptyBaselineCoupled('link', { dsp: 'zero', audio: null }));
  assert.ok(emptyBaselineCoupled('sharc', { dsp: 'sharc', audio: {} }));
  assert.ok(!emptyBaselineCoupled('sharc', { dsp: 'sharc', audio: null }));
});

test('one mapping from device capability and asked mode to the mode run, DIGI_DSP_FORCE only on a SHARC device', () => {
  // a SHARC device runs what was asked; the force wins there
  assert.equal(dspOnDevice('dn2', 'zero'), 'zero');
  assert.equal(resolveDsp({ device: 'dn2' }, ''), 'link');
  assert.equal(resolveDsp({ device: 'dn2', dsp: 'zero' }, 'sharc'), 'sharc');
  assert.equal(resolveDsp({ device: 'dt2', dsp: 'sharc' }, 'link'), 'link');
  assert.throws(() => resolveDsp({ device: 'dn2' }, 'zero'), /DIGI_DSP_FORCE is sharc or link/);
  // a peer-CPU device: sharc means the real peer program; the force leaves its declared mode alone
  assert.equal(dspOnDevice('st', 'sharc'), 'cold');
  assert.equal(resolveDsp({ device: 'st' }, ''), 'link');
  assert.equal(resolveDsp({ device: 'st', dsp: 'sharc' }, ''), 'cold');
  for (const forced of ['sharc', 'link'])
    for (const dsp of ['cold', 'zero', 'link'] as const)
      assert.equal(resolveDsp({ device: 'st', dsp }, forced), dsp, `${dsp} under DIGI_DSP_FORCE=${forced}`);
});

test('a peer-CPU device has no code channel, so its link is no empty start', async () => {
  assert.ok(!acksCodeChannel('link', true) && !acksCodeChannel('sharc', true));
  await assert.rejects(
    Session.start({ device: 'st', firmware: '1.42', dsp: 'link', runtime: { reuse: true }, startEmpty: true }),
    /empty startup requires a reusable coupled session/,
  );
});

test('empty startup rejects sessions that cannot defer a reusable coupled baseline', async () => {
  for (const options of [
    { dsp: 'cold' as const, runtime: { reuse: true } },
    { dsp: 'zero' as const, runtime: { reuse: true } },
    { dsp: 'sharc' as const },
    { dsp: 'sharc' as const, runtime: {} },
    { dsp: 'link' as const, runtime: {} },
  ]) {
    await assert.rejects(
      Session.start({ device: 'dn2', firmware: '1.12', ...options, startEmpty: true }),
      /empty startup requires a reusable coupled session/,
    );
  }
});

test('key names resolve per device through its key table; an unknown name throws', () => {
  for (const { id } of registry().devices) {
    assert.equal(button('Trig 16', id), button('trig_16', id));
    assert.equal(button(7, id), 7);
    assert.throws(() => button('nope', id), /unknown panel key/);
  }
  assert.equal(encoder('enc a'), 1);
});

test('golden writes only under UPDATE_GOLDENS=1', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-golden-'));
  const file = path.join(dir, 'g.json');
  const prev = process.env.UPDATE_GOLDENS;
  try {
    delete process.env.UPDATE_GOLDENS;
    assert.throws(() => golden(file, 'a', 1));
    process.env.UPDATE_GOLDENS = '1';
    golden(file, 'a', { x: 1 });
    delete process.env.UPDATE_GOLDENS;
    golden(file, 'a', { x: 1 });
    assert.throws(() => golden(file, 'a', { x: 2 }));
  } finally {
    if (prev === undefined) delete process.env.UPDATE_GOLDENS;
    else process.env.UPDATE_GOLDENS = prev;
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('runtime provenance accepts matching stock bytes and rejects forced or stale ready inputs', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-provenance-'));
  const syx = path.join(dir, 'stock.syx');
  fs.writeFileSync(syx, 'stock fixture');
  const inputs = { syx, readyDir: dir, cfSnapshot: '', dspImage: '', dspState: '' };
  const source = { syx_sha256: createHash('sha256').update('stock fixture').digest('hex'), intc_force: false };
  const write = (value: object) => fs.writeFileSync(path.join(dir, 'SOURCE.json'), JSON.stringify(value));
  try {
    write(source);
    validateRuntimeInputs(inputs);
    write({ ...source, intc_force: true });
    assert.throws(() => validateRuntimeInputs(inputs), /provenance mismatch/);
    write({ ...source, syx_sha256: 'stale' });
    assert.throws(() => validateRuntimeInputs(inputs), /provenance mismatch/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('coupled launch defaults follow actual firmware bytes and preserve explicit overrides', () => {
  const dt2 = Buffer.from('stock DT2 fixture');
  const dn2 = Buffer.from('stock DN2 fixture');
  const sha = (bytes: Buffer) => createHash('sha256').update(bytes).digest('hex');
  const table = JSON.stringify({
    [sha(dt2)]: { fast_regions: 'dt2-regions', blocktrans: 'dt2-roots', fallback_regions: 'dt2-fallback' },
    [sha(dn2)]: { fast_regions: 'dn2-regions', blocktrans: 'dn2-roots' },
  });
  const read = vi.spyOn(fs, 'readFileSync');
  const firmware = (bytes: Buffer) => read.mockReturnValueOnce(bytes).mockReturnValueOnce(table);
  try {
    firmware(dt2);
    assert.deepEqual(coupledEnv('same-path.syx', 'dn2', {}), {
      SHARC_FAST_REGIONS: 'dt2-regions',
      SHARC_BLOCKTRANS: 'dt2-roots',
      SHARC_FAST_FALLBACK_REGIONS: 'dt2-fallback',
    });
    for (const explicit of ['', 'ordinary-roots']) {
      firmware(dt2);
      assert.deepEqual(coupledEnv('dt2.syx', 'dn2', { SHARC_FAST_REGIONS: explicit }), {
        SHARC_FAST_REGIONS: explicit,
        SHARC_BLOCKTRANS: 'dt2-roots',
      });
    }
    for (const fallback of ['', 'explicit-fallback']) {
      firmware(dt2);
      assert.deepEqual(
        coupledEnv('dt2.syx', 'dn2', {
          SHARC_FAST_REGIONS: '',
          SHARC_FAST_FALLBACK_REGIONS: fallback,
        }),
        {
          SHARC_FAST_REGIONS: '',
          SHARC_BLOCKTRANS: 'dt2-roots',
          SHARC_FAST_FALLBACK_REGIONS: fallback,
        },
      );
    }
    firmware(dt2);
    assert.deepEqual(coupledEnv('dt2.syx', 'dn2', { SHARC_FAST_AUTO: '10,100' }), {
      SHARC_FAST_REGIONS: 'dt2-regions',
      SHARC_BLOCKTRANS: 'dt2-roots',
    });
    firmware(dn2); // Replacing bytes at the same path must not reuse DT2's defaults.
    assert.deepEqual(coupledEnv('same-path.syx', 'dn2', {}), {
      SHARC_FAST_REGIONS: 'dn2-regions',
      SHARC_BLOCKTRANS: 'dn2-roots',
    });
    firmware(dn2);
    assert.deepEqual(coupledEnv('dn2.syx', 'dn2', { SHARC_FAST_REGIONS: '', SHARC_BLOCKTRANS: 'explicit' }), {
      SHARC_FAST_REGIONS: '',
      SHARC_BLOCKTRANS: 'explicit',
    });
    firmware(dt2); // The DT2 core reads the lists with the `_2` suffix.
    assert.deepEqual(coupledEnv('dt2.syx', 'dt2', {}), {
      SHARC_FAST_REGIONS_2: 'dt2-regions',
      SHARC_BLOCKTRANS_2: 'dt2-roots',
      SHARC_FAST_FALLBACK_REGIONS_2: 'dt2-fallback',
    });
    firmware(Buffer.from('unknown firmware'));
    assert.deepEqual(coupledEnv('unknown.syx', 'dn2', {}), {});
    assert.deepEqual(coupledEnv('not-read.syx', 'dn2', { DIGI_EMU_FAST: '0' }), {});
  } finally {
    read.mockRestore();
  }
});

test('stock images come from DIGI_FIRMWARE_DIR, else firmware/ of the repository', () => {
  const root = repoRoot();
  assert.equal(firmwareDir({}), path.join(root, 'firmware'));
  assert.equal(firmwareDir({ DIGI_FIRMWARE_DIR: 'elsewhere/fw' }), path.join(root, 'elsewhere/fw'));
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-firmware-'));
  const prev = process.env.DIGI_FIRMWARE_DIR;
  try {
    process.env.DIGI_FIRMWARE_DIR = dir;
    assert.equal(firmwareDir(), dir);
    // The folder is empty, so the error names the .syx in it.
    assert.throws(
      () => resolveInputs('dn2', '1.12'),
      (e: Error) => e.message.startsWith(path.join(dir, 'Digitone_II_OS1.12.syx')),
    );
  } finally {
    if (prev === undefined) delete process.env.DIGI_FIRMWARE_DIR;
    else process.env.DIGI_FIRMWARE_DIR = prev;
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
