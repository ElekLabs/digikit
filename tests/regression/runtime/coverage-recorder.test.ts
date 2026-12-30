import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { HOST_COUNT, HOST_DIR_BYTES, HOST_DIR_MAGIC, HOST_DIR_READY, HOST_ID } from '@digi/dk-session';
import { planOfImage, readTables } from './coverage-recorder.ts';

const DIR_AT = 0x4000_0400;
const INDEX_AT = 0x4000_0000;

/** A guest whose memory is the host directory (`published` statics) and zeros elsewhere. */
function guest(published: Partial<Record<keyof typeof HOST_ID, number>>) {
  const dir = Buffer.alloc(HOST_DIR_BYTES);
  dir.writeUInt32BE(HOST_DIR_MAGIC, 0);
  dir.writeUInt32BE(HOST_COUNT, 4);
  dir.writeUInt32BE(HOST_DIR_READY, 8);
  for (const [name, at] of Object.entries(published))
    dir.writeUInt32BE(at, 12 + 4 * HOST_ID[name as keyof typeof HOST_ID]);
  const memPeek = async (at: number) =>
    at >= DIR_AT && at < DIR_AT + HOST_DIR_BYTES ? dir.readUInt32BE(at - DIR_AT) : 0;
  return { client: { memPeek } } as never;
}

const maps = (loader: object) =>
  ({
    ship: JSON.stringify({ key: { loader } }),
    symbols: { DKRT_INDEX: INDEX_AT, DKRT_HOST_DIR: DIR_AT, dyndsp_info: 0x4000_0800 },
  }) as never;

describe('coverage tables of a loaded runtime', () => {
  it('reads the core tables only when no system package is loaded', async () => {
    const snapshot = await readTables(guest({}), maps({ modules: 2, dsp: true, providers: 1 }));
    expect(Object.keys(snapshot)).toEqual(['DKRT_INDEX', 'DKRT_HOST_DIR', 'dyndsp_info']);
  });

  it('adds the package statics the directory publishes', async () => {
    const snapshot = await readTables(
      guest({ DSP_RANGES: 0x4001_1000, PROVIDERS: 0x4001_2000 }),
      maps({ modules: 2, dsp: true, providers: 1 }),
    );
    expect(Object.keys(snapshot)).toEqual([
      'DKRT_INDEX',
      'DKRT_HOST_DIR',
      'DKRT_DSP_RANGES',
      'dyndsp_info',
      'DKRT_PROVIDERS',
    ]);
  });
});

describe('the plan of a recorded image', () => {
  const dir = () => fs.mkdtempSync(path.join(os.tmpdir(), 'cov-plan-'));
  const plan = (sha: string) => JSON.stringify({ output: { syx_sha256: sha } });

  it('is the plan file of the run directory whose output is the image', () => {
    const d = dir();
    fs.writeFileSync(path.join(d, 'a.plan.json'), plan('aaaa'));
    fs.writeFileSync(path.join(d, 'b.plan.json'), plan('bbbb'));
    fs.writeFileSync(path.join(d, 'torn.plan.json'), '{');
    expect(planOfImage(d, 'bbbb')).toBe(path.join(d, 'b.plan.json'));
    expect(planOfImage(d, 'cccc')).toBeUndefined();
  });

  it('is absent when the run directory is gone', () => {
    expect(planOfImage(path.join(os.tmpdir(), 'cov-plan-none'), 'aaaa')).toBeUndefined();
    expect(planOfImage(undefined, 'aaaa')).toBeUndefined();
  });
});
