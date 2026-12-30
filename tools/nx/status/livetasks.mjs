// Running Nx tasks from the process table. Every process below an Nx task inherits NX_TASK_TARGET_PROJECT and
// NX_TASK_TARGET_TARGET (parsePsEnv keeps only those two), so a task is the set of processes that carry the same
// "project:target" in one lane; it started when its oldest process did. No Nx file is read: Nx writes its history
// at the end of a run, and the launcher keeps no event log.

// `procs` (parsePs), `extra` ({ pid: { task } } from parsePsEnv), `lanes` (Map pid -> lane, as attribute() gives).
// Processes reparented to init are leftovers of an ended task (an orphaned emulator), not a running task.
// Returns [{ lane, id, ageS, pids }].
export const liveTasks = ({ procs, extra, lanes }) => {
  const by = new Map();
  for (const p of procs) {
    const id = extra[p.pid]?.task;
    if (!id || p.ppid === 1) continue;
    const lane = lanes.get(p.pid) ?? '';
    const key = `${lane}\0${id}`;
    const t = by.get(key) ?? { lane, id, ageS: 0, pids: 0 };
    t.ageS = Math.max(t.ageS, p.ageS);
    t.pids += 1;
    by.set(key, t);
  }
  return [...by.values()].toSorted((a, b) => b.ageS - a.ageS);
};
