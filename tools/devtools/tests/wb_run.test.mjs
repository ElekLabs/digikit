import { beforeAll, describe, expect, it, vi } from 'vitest';
import { CAP } from '../../../packages/dk-session/src/gen_proto.ts';
import { setFitReader } from '../../../packages/workbench-core/src/modules/fit.ts';
import { bootSelection, runCommand, runModule } from '../wb_run.mjs';
import { transferCli } from '../wb_transfer.mjs';

const fail = (message) => {
  throw new Error(message);
};

const MODULE = { id: 'test/voice', path: 'modules/machine/test-voice.dkm', needs: {} };
const DEBUG = { id: 'digikit/debug', path: 'modules/tool/digikit-debug.dkm', needs: {} };
const OTHER = 'modules/fx/other.dkm';

/** A device with `other.dkm` selected. `after` is what the new boot reports. */
function fakeDevice({ after = {}, restart, safeNow = false, selected = [OTHER], stableAt = 0 } = {}) {
  let booted = false;
  let now = 0;
  const info = () => ({
    runtime: 100,
    port: 'dt2',
    image_id: 'aa',
    caps: 1 << CAP.POOLS,
    safe_mode: booted ? !!after.safe : safeNow,
    boot: { reason: (booted ? after.safe : safeNow) ? 1 : 0, coreCause: 0, stable: now >= stableAt, results: [] },
  });
  return {
    clock: { now: async () => now, pause: async (ms) => void (now += ms) },
    time: () => now,
    info: async () => info(),
    capacity: async () => [],
    list: async () => selected.map((p) => ({ path: p })),
    loadStates: async () =>
      booted
        ? (after.loads ?? [
            { name: 'digikit-debug.dkm', result: 0 },
            { name: 'test-voice.dkm', result: 0 },
          ])
        : selected.map((p) => ({ name: p.split('/').at(-1), result: 0 })),
    select: vi.fn(),
    restart: vi.fn(async () => {}),
    waitForRestart: async () => {
      if (restart) throw new Error(restart);
      booted = true;
      return [];
    },
  };
}

async function run(device, { options = {}, refuse, moved = [], conflicts = [], selection } = {}) {
  const installed = [];
  const lines = [];
  const errors = [];
  const follow = vi.fn();
  const logCheck = { restarting: vi.fn(), restarted: vi.fn() };
  const prepare = async () => ({
    module: MODULE,
    debug: DEBUG,
    planMoves: async () => ({ conflicts, moved, selection }),
    install: async (id) => {
      installed.push(id);
      return id === refuse ? { refused: [{ module: id, service: 'lfo', kind: 'missing' }] } : {};
    },
  });
  const result = await runModule(
    {
      session: device,
      prepare,
      follow,
      logCheck,
      emit: () => {},
      log: (t) => lines.push(t),
      error: (t) => errors.push(t),
    },
    { target: '--emu', ...options },
  );
  return { ...result, installed, lines: lines.join('\n'), errors: errors.join('\n'), follow, logCheck };
}

beforeAll(() => {
  setFitReader({ fit: () => ({ each: [null], set: null, line: '' }) });
});

describe('wb run', () => {
  it('ends loaded with the module added to the selection and the log shown', async () => {
    const device = fakeDevice();
    const r = await run(device);
    expect(r.end).toBe('loaded');
    expect(device.select).toHaveBeenCalledWith([OTHER, DEBUG.path, MODULE.path]);
    expect(r.follow).toHaveBeenCalledWith(10);
    expect(r.logCheck.restarted).toHaveBeenCalled();
  });

  it('replaces the selection with the module and the debug module under --only', async () => {
    const device = fakeDevice();
    const r = await run(device, { options: { only: true } });
    expect(device.select).toHaveBeenCalledWith([DEBUG.path, MODULE.path]);
    // the way back
    expect(r.lines).toContain(`the selection before: ${OTHER}`);
  });

  it('does not rewrite a selection that a safe boot may report cut short', async () => {
    const selected = Array.from({ length: 8 }, (_, i) => `modules/fx/m${i}.dkm`);
    const cut = fakeDevice({ safeNow: true, selected });
    const r = await run(cut);
    expect([r.end, r.installed]).toEqual(['failed', []]);
    expect(cut.select).not.toHaveBeenCalled();
    expect((await run(fakeDevice({ safeNow: true, selected: selected.slice(1) }))).end).toBe('loaded');
    expect((await run(fakeDevice({ selected }))).end).toBe('loaded');
  });

  it('takes the selection from the plan when a file moved since the last boot', async () => {
    // the last boot named voice.dkm, and a run without a restart has moved it
    const device = { ...fakeDevice({ selected: ['modules/voice.dkm'] }), list: async () => [{ path: MODULE.path }] };
    const r = await run(device, { selection: [OTHER, MODULE.path] });
    expect(r.end).toBe('loaded');
    expect(device.select).toHaveBeenCalledWith([OTHER, MODULE.path, DEBUG.path]);
  });

  it('writes nothing when the selection would hold too many modules', async () => {
    const r = await run(fakeDevice(), { selection: Array.from({ length: 63 }, (_, i) => `modules/fx/m${i}.dkm`) });
    expect([r.end, r.installed]).toEqual(['failed', []]);
    expect(r.errors).toContain('Nothing on the device changed.');
  });

  it('writes nothing when the card holds two different files of the module', async () => {
    const conflicts = [{ id: MODULE.id, path: 'modules/tool/test-voice.dkm', to: MODULE.path }];
    const device = fakeDevice();
    const r = await run(device, { conflicts });
    expect([r.end, r.installed]).toEqual(['refused', []]);
    expect(r.errors).toContain(conflicts[0].path);
    expect(device.select).not.toHaveBeenCalled();
  });

  it('restarts only when the running boot counts as good, or never will', async () => {
    const at = async (options) => {
      const device = fakeDevice(options);
      let restartedAt;
      device.restart.mockImplementation(async () => void (restartedAt = device.time()));
      const { end } = await run(device);
      return [end, restartedAt];
    };
    expect(await at({ stableAt: 0 })).toEqual(['loaded', 0]);
    expect(await at({ stableAt: 12_000 })).toEqual(['loaded', 12_000]);
    expect(await at({ stableAt: Infinity })).toEqual(['loaded', 60_000]);
    // a safe boot never becomes a good one: its restart brings the modules back
    expect(await at({ stableAt: Infinity, safeNow: true })).toEqual(['loaded', 0]);
  });

  it('stops after the selection under --no-restart', async () => {
    const device = fakeDevice();
    const r = await run(device, { options: { restart: false } });
    expect(r.end).toBe('selected');
    expect(device.restart).not.toHaveBeenCalled();
  });

  it('keeps a selected module once when its file moved to the module path', () => {
    expect(
      bootSelection({
        before: ['modules/voice.dkm', 'modules/x.dkm'],
        moved: [
          ['modules/voice.dkm', MODULE.path],
          ['modules/x.dkm', 'modules/tool/a-x.dkm'],
        ],
        add: [DEBUG.path, MODULE.path],
      }),
    ).toEqual([MODULE.path, 'modules/tool/a-x.dkm', DEBUG.path]);
  });

  it('selects nothing and does not restart when the install refuses the module', async () => {
    const device = fakeDevice();
    const r = await run(device, { refuse: MODULE.id });
    expect(r.end).toBe('refused');
    expect(r.installed).toEqual([MODULE.id]);
    expect(r.errors).toContain('Nothing on the device changed.');
    expect(device.select).not.toHaveBeenCalled();
    expect(device.restart).not.toHaveBeenCalled();
  });

  it('installs a module that will not fit only with --force', async () => {
    setFitReader({ fit: () => ({ each: [{ describe: 'DSP memory short' }], set: null, line: '' }) });
    const refused = await run(fakeDevice());
    const forced = await run(fakeDevice(), { options: { force: true } });
    setFitReader({ fit: () => ({ each: [null], set: null, line: '' }) });
    expect([refused.end, refused.installed]).toEqual(['refused', []]);
    expect(forced.end).toBe('loaded');
  });

  it("ends refused with the runtime's reason when the boot did not load the module", async () => {
    const loads = [{ name: 'test-voice.dkm', result: -73 }];
    const r = await run(fakeDevice({ after: { loads } }));
    expect(r.end).toBe('refused');
    expect(r.reason).toContain('did not load: ');
    expect(r.follow).not.toHaveBeenCalled();
  });

  it('ends in safe mode although LOADS shows no refusal', async () => {
    const r = await run(fakeDevice({ after: { safe: true } }));
    expect(r.end).toBe('safe');
  });

  it('says what is on the device when it does not come back', async () => {
    const r = await run(fakeDevice({ restart: 'no new boot' }));
    expect(r.end).toBe('no-boot');
    expect(r.errors).toContain(`the boot selection is: ${OTHER}, ${DEBUG.path}, ${MODULE.path}`);
    expect(r.errors).toContain(`The selection before was: ${OTHER}.`);
    expect(r.logCheck.restarted).not.toHaveBeenCalled();
  });

  it('refuses run and transfer without exactly one target and opens nothing', async () => {
    const targets = [
      { opts: { port: 'Digitakt' }, portGiven: false },
      { opts: { port: 'Digitakt', emu: true }, portGiven: true },
    ];
    for (const target of targets) {
      const open = vi.fn();
      await expect(runCommand({ rest: [MODULE.id], ...target, withLink: open, fail })).rejects.toThrow('target');
      await expect(transferCli({ sub: 'restart', rest: [], ...target, withSession: open, fail })).rejects.toThrow(
        'target',
      );
      expect(open).not.toHaveBeenCalled();
    }
  });
});
