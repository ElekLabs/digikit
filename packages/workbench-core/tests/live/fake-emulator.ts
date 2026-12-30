// The emulator's measuring calls as the controller answers them (docs/CONTROL.md), without an emulator: coverage, `cf.profile` and the PC probe
// hold the state a client can turn on, and `run` is what the guest did since.
import type { EmuRpc } from '../../src/host/host.ts';

export interface Did {
  /** PC samples of the main processor or of the peer, with their weights. */
  samples?: [number, number][];
  idle?: number;
  ran?: number[];
  /** Entered addresses, each with the return address on the stack. */
  calls?: [number, number][];
}

export function createFakeEmulator({ peer = false } = {}) {
  let generation = 0;
  let ranges: [number, number][] = [];
  let hits = new Set<number>();
  const off = () => ({ enabled: false, restarts: 0, owner: null as string | null });
  const cores = { main: off(), peer: off() };
  const did: Record<'main' | 'peer', Required<Pick<Did, 'samples' | 'idle'>>> = {
    main: { samples: [], idle: 0 },
    peer: { samples: [], idle: 0 },
  };
  let probes: { pc: number; label: string; count: number; returns: number[] }[] = [];
  let keep = 8;
  const fake = {
    gone: false,
    /** A method that answers with an error while the coverage records. */
    brokenWhileRecording: undefined as string | undefined,
    /** The interval of the last start of each core's profile. */
    interval: {} as Partial<Record<'main' | 'peer', number>>,
    run(work: Did, core: 'main' | 'peer' = 'main') {
      if (cores[core].enabled) {
        did[core].samples.push(...(work.samples ?? []));
        did[core].idle += work.idle ?? 0;
      }
      if (ranges.length) for (const address of work.ran ?? []) hits.add(address);
      for (const [pc, back] of work.calls ?? []) {
        for (const probe of probes.filter((p) => p.pc === pc)) {
          probe.count++;
          if (probe.returns.length < keep) probe.returns.push(back);
        }
      }
    },
    /** A firmware load: a new runtime, with what a client switched on armed again and its counts from zero. */
    reload() {
      generation++;
      hits = new Set();
      for (const core of ['main', 'peer'] as const) {
        did[core] = { samples: [], idle: 0 };
        if (cores[core].enabled) cores[core].restarts++;
      }
    },
    /** What a client left switched on. */
    on: () => [
      ...(ranges.length ? ['coverage'] : []),
      ...(cores.main.enabled ? ['cf.profile main'] : []),
      ...(cores.peer.enabled ? ['cf.profile peer'] : []),
      ...probes.map((p) => `probe ${p.label}`),
    ],
    rpc: {
      async call<T>(method: string, params: Record<string, unknown> = {}): Promise<T> {
        if (fake.gone) throw new Error('the emulator is gone');
        if (ranges.length && fake.brokenWhileRecording === method) throw new Error(`${method} failed`);
        return answer(method, params) as T;
      },
    } satisfies EmuRpc,
  };

  function answer(method: string, params: Record<string, unknown>): unknown {
    switch (method) {
      case 'status':
        return { dsp: peer ? 'peer' : 'zero' };
      case 'coverage.start':
        ranges = params.ranges as [number, number][];
        hits = new Set();
        return {};
      case 'coverage.stop':
        ranges = [];
        return {};
      case 'coverage.dump': {
        const dump = { generation, ranges, hits: [...hits].toSorted((a, b) => a - b) };
        if (params.reset) hits = new Set();
        return dump;
      }
      case 'cf.profile': {
        const core = (params.core as 'main' | 'peer' | undefined) ?? 'main';
        if (params.enable !== undefined) {
          const enabled = params.enable as boolean;
          cores[core] = {
            enabled,
            restarts: 0,
            owner: enabled ? ((params.owner as string | undefined) ?? null) : null,
          };
          did[core] = { samples: [], idle: 0 };
          if (params.enable) fake.interval[core] = params.interval as number | undefined;
          return {};
        }
        const { samples, idle } = did[core];
        const busy = samples.reduce((sum, [, weight]) => sum + weight, 0);
        return {
          ...cores[core],
          paths: [
            { path: 'run_fast', instructions: busy },
            { path: 'idle_skip', instructions: idle },
          ],
          pc_samples: samples.map(([pc, weight]) => [`0x${pc.toString(16)}`, weight]),
        };
      }
      case 'pc.probe.set':
        keep = (params.keep as number | undefined) ?? 8;
        probes = (params.probes as { pc: number; label: string }[]).map((p) => ({ ...p, count: 0, returns: [] }));
        return {};
      case 'pc.probe.clear':
        probes = probes.map((p) => ({ ...p, count: 0, returns: [] }));
        return {};
      case 'pc.probe.report':
        return {
          probes: probes.map((p) => ({
            pc: `0x${p.pc.toString(16)}`,
            label: p.label,
            count: p.count,
            hits: p.returns.map((back) => ({ stack: [`0x${back.toString(16)}`] })),
          })),
        };
      default:
        throw new Error(`unknown method ${method}`);
    }
  }

  return fake;
}
