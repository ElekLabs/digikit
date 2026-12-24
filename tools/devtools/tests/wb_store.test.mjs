import { readFileSync, writeFileSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { decodeModulesPage } from '../../../packages/dk-session/src/index.ts';
import { CAP } from '../../../packages/dk-session/src/gen_proto.ts';
import { storeCommand } from '../wb_store.mjs';

const fail = (message) => {
  throw new Error(message);
};

/** `store SUB ...rest` over a fake session: the lines it printed and the statuses it reported. */
async function run(sub, rest, session, target = { opts: { emu: true }, portGiven: false }) {
  const lines = [];
  const withSession = vi.fn((body) => body(session));
  const setStatus = vi.fn();
  await storeCommand({
    sub,
    rest,
    ...target,
    withSession,
    fail,
    setStatus,
    log: (l) => lines.push(l),
    error: () => {},
  });
  return { setStatus, lines };
}

const recorded = (name) =>
  decodeModulesPage(
    Uint8Array.from(
      Buffer.from(
        JSON.parse(readFileSync(new URL(`../../../tests/fixtures/protocol/${name}.json`, import.meta.url), 'utf8')).hex,
        'hex',
      ),
    ),
    1 << CAP.MODULE_SECTIONS,
  );

describe('wb store', () => {
  it('refuses a command without exactly one target and opens nothing', async () => {
    for (const target of [
      { opts: { port: 'Digitakt' }, portGiven: false },
      { opts: { port: ' ' }, portGiven: true },
      { opts: { port: 'Digitakt', emu: true }, portGiven: true },
    ]) {
      const session = { clear: vi.fn() };
      const withSession = vi.fn((body) => body(session));
      await expect(storeCommand({ sub: 'clear', rest: [], ...target, withSession, fail })).rejects.toThrow('target');
      expect(withSession).not.toHaveBeenCalled();
    }
  });

  // the expected lines are what tools/device/dkupload.py prints for the same recorded replies
  it('prints the modules of a recorded reply', async () => {
    const { lines } = await run('modules', [], { loaded: async () => recorded('modules-reply') });
    expect(lines).toEqual([
      'arena free 1000 (largest 500), dsp area free 2000 (largest 1500), 2 module(s)',
      '0  sine  v1.2.3  needs 11.4.0  cf 0x40000000+0x1000  dsp 0x0+0x200  rows 0x5  types 16,30  faults 3  GUARD OFF',
      '1  gain  v1.2.3  needs 11.4.0  cf 0x40002000+0x1000  dsp 0x40+0x200  rows 0x0  types -  faults 0',
    ]);
  });

  it('prints the services of a recorded reply after the modules', async () => {
    const { lines } = await run('modules', [], { loaded: async () => recorded('modules-reply-services') });
    expect(lines.slice(2)).toEqual([
      '8  machines  service v2.0.0  cf 0x40010000+0x1000  file deadbeef',
      '11  lfo  service v1.0.1  cf 0x40020000+0x1000  file 000000a5',
    ]);
  });

  const info = {
    protocol: 1,
    runtime: 0x001000,
    caps: (1 << CAP.LOG) | (1 << CAP.POOLS) | (1 << 31),
    image_id: null,
    port: 'DT2',
    free_bytes: 4096,
    max_chunk: 32768,
    safe_mode: false,
    upload_open: true,
    card_read_only: false,
    log_sink: true,
    fault_found: false,
    log_oldest: 0,
    log_newest: 0,
  };

  it('prints INFO and one capacity line per pool', async () => {
    const pools = [
      { owner: 0xdd5e607e, name: 0x65bba5e8, limit: 524288, used: 64, largest: 522816, limitKind: 0 },
      { owner: 1, name: 2, limit: 8, used: 1, largest: 0, limitKind: 99 },
    ];
    const { lines } = await run('info', [], { info: async () => info, capacity: async () => pools });
    expect(lines).toEqual([
      'protocol: 1',
      'runtime: 0.16.0 (4096)',
      'caps: LOG POOLS bit31',
      'image_id: None',
      'port: DT2',
      'free_bytes: 4096',
      'max_chunk: 32768',
      'safe: False',
      'upload_open: True',
      'card_read_only: False',
      'debug_on: True',
      'crash_found: False',
      'log_oldest: 0',
      'log_newest: 0',
      expect.stringMatching(/^capacity core\.arena: 64\/524288 \(\w+ limit\) {2}largest free 522816$/),
      'capacity 0x00000001.0x00000002: 1/8 (kind 99 limit)',
    ]);
  });

  it('says that an older runtime reports no capacity', async () => {
    const capacity = vi.fn();
    const { lines } = await run('info', [], { info: async () => ({ ...info, caps: null }), capacity });
    expect(lines.at(-1)).toBe('capacity: not reported by this runtime (needs 0.16.0)');
    expect(capacity).not.toHaveBeenCalled();
  });

  it('puts a file without a path into modules/', async () => {
    const dir = mkdtempSync(path.join(tmpdir(), 'wb-store-'));
    try {
      const file = path.join(dir, 'pluck.dkm');
      writeFileSync(file, 'abc');
      const session = { put: vi.fn(async () => {}), verifyFile: vi.fn(async () => true) };
      const { lines } = await run('put', [file], session);
      expect(session.put).toHaveBeenCalledWith('modules/pluck.dkm', Uint8Array.from(Buffer.from('abc')));
      expect(lines[0]).toMatch(/^modules\/pluck\.dkm: 3 bytes in /);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  // wb's log check sets the exit status when the link closes, before the command returns: a success must leave it alone
  it('reports a status only when the command fails', async () => {
    const ok = await run('rm', ['modules/a.dkm'], { delete: async () => {} });
    expect(ok.setStatus).not.toHaveBeenCalled();
    const refused = await run('rm', ['modules/a.dkm'], { delete: () => Promise.reject(new Error('refused')) });
    expect(refused.setStatus).toHaveBeenCalledWith(1);
  });
});
