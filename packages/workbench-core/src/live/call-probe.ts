// The emulator's ColdFire PC probe as an instrument of a live measurement: how often the watched function was entered, and from where. A probe
// that another set is left alone.
import type { PcProbeReport } from '@digi/control-client';
import type { EmuRpc } from '../host/host.ts';
import { errorText } from '@digi/error-text';
import type { CallReading } from './live-source.ts';

const LABEL = 'live-run';
/** Hits of one window whose return address is kept; every hit is counted. */
export const KEPT_CALLS = 256;

export function createCallProbe(rpc: EmuRpc) {
  let watched: number | undefined;
  let note: string | undefined;

  const report = () => rpc.call<PcProbeReport>('pc.probe.report');
  const ours = (r: PcProbeReport) => r.probes.every((p) => p.label === LABEL);
  const set = (probes: object[]) => rpc.call('pc.probe.set', { keep: KEPT_CALLS, probes });

  const release = async () => {
    if (watched === undefined) return;
    watched = undefined;
    try {
      if (ours(await report())) await set([]);
    } catch {
      // the emulator is gone, and its probe with it
    }
  };

  return {
    note: () => note,
    watching: () => watched !== undefined,
    /** Remove a probe of ours that a measurement which never ended left set. */
    async takeBack(): Promise<void> {
      try {
        const left = await report();
        if (left.probes.length && ours(left)) await set([]);
      } catch {
        // nothing is loaded that could hold one
      }
    },
    async watch(entry: number | undefined): Promise<void> {
      note = undefined;
      if (entry === undefined) return release();
      try {
        if (!ours(await report())) {
          watched = undefined;
          note = 'Calls are not counted: the emulator’s PC probe is in use by another tool.';
          return;
        }
        await set([{ pc: entry, label: LABEL, stack: 1 }]);
        watched = entry;
      } catch (error) {
        note = `Calls are not counted: ${errorText(error)}`;
      }
    },
    /** The calls since the last read. */
    async read(): Promise<CallReading | undefined> {
      if (watched === undefined) return undefined;
      const answer = await report();
      const probe = answer.probes[0];
      if (!probe || !ours(answer) || Number(probe.pc) !== watched) {
        watched = undefined;
        note = 'Calls are not counted: another tool took over the PC probe.';
        return undefined;
      }
      await rpc.call('pc.probe.clear');
      const returns = probe.hits.flatMap((hit) => (hit.stack[0] ? [Number(hit.stack[0])] : []));
      return { entry: watched, calls: probe.count, returns };
    },
    release,
  };
}
