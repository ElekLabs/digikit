// Emulator slots and their waiters, read from `<git common dir>/emu-slots/` (tools/devtools/emu-slot.mjs).
import { durationName } from '../device-timings.mjs';
import { processKind, subtree } from './processes.mjs';
import { MODE_CORES } from '../resources.mjs';

const json = (text) => {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
};

// A run is flagged when it has taken more than this multiple of the last passing run.
export const OVER_FACTOR = 1.5;

// Slot holders: live pids in `slot-*` locks, with the identity the holder wrote beside the lock (`holder-<pid>.json`).
export const readHolders = ({ io, dir, procs, now }) =>
  (io.readdir(dir) ?? [])
    .filter((name) => /^slot-\d+$/.test(name))
    .flatMap((name) => {
      const pid = Number.parseInt(io.read(`${dir}/${name}`) ?? '', 10);
      if (!(pid > 0) || !io.alive(pid)) return [];
      const info = json(io.read(`${dir}/holder-${pid}.json`) ?? '') ?? {};
      const tree = subtree(procs, pid);
      const emulator = tree.filter((p) => processKind(p) === 'digi-emud');
      // CPU of every process below the holder, by kind: coupled runs have the work in coupled-run, not in digi-emud.
      const kinds = {};
      for (const p of tree) {
        const k = (kinds[processKind(p)] ??= { cpu: 0, n: 0 });
        k.cpu += p.cpu;
        k.n += 1;
      }
      const lastPassS = Number(io.read(`${dir}/durations/${durationName(info.target ?? '')}`) ?? '') || undefined;
      const ageS = info.at ? Math.max(0, (now - info.at) / 1000) : (tree[0]?.ageS ?? 0);
      const mode = info.mode ?? 'zero';
      return [
        {
          slot: name,
          pid,
          lane: info.lane,
          target: info.target,
          mode,
          cores: Number(info.cores) || MODE_CORES[mode] || MODE_CORES.zero,
          cpu: tree.reduce((sum, p) => sum + p.cpu, 0),
          kinds,
          emulatorPids: emulator.map((p) => p.pid),
          ageS,
          lastPassS,
          over: lastPassS !== undefined && ageS > OVER_FACTOR * lastPassS,
          overByS: lastPassS !== undefined && ageS > OVER_FACTOR * lastPassS ? ageS - lastPassS : undefined,
        },
      ];
    });

// Waiter tickets of live pids, longest wait first. `reason` is the last admission decision the waiter wrote.
export const readWaiters = ({ io, dir, now }) =>
  (io.readdir(dir) ?? [])
    .filter((name) => /^wait-\d+\.\d+$/.test(name))
    .flatMap((name) => {
      const pid = Number.parseInt(name.slice(5), 10);
      const ticket = json(io.read(`${dir}/${name}`) ?? '');
      if (!io.alive(pid) || !ticket) return [];
      return [
        {
          pid,
          lane: ticket.lane,
          target: ticket.target,
          mode: ticket.mode ?? (ticket.cores > MODE_CORES.zero ? 'sharc' : 'zero'),
          cores: ticket.cores,
          waitedS: Math.max(0, (now - ticket.at) / 1000),
          reason: ticket.decision?.reason,
          idle: ticket.decision?.idle,
          needed: ticket.decision?.needed,
        },
      ];
    })
    .toSorted((a, b) => b.waitedS - a.waitedS);
