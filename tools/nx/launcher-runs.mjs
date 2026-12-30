// The outermost Nx launcher runs alive on the machine, one small sidecar `<dir>/<pid>.json` each, so a run can share the Nx tasks
// (resources.mjs nxTaskShare) with the others. `dir` sits beside the benchlock (out/.benchlock.runs; out/ is one folder for the main
// tree and every lane). Liveness is passed in. A run's own children (a gate's nx, a task that calls the launcher) carry
// DIGI_NX_LAUNCHER=<pid of the outermost run> and are not counted: they inherit its share.
import { mkdirSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { pidAlive } from './resources.mjs';

export const LAUNCHER_ENV = 'DIGI_NX_LAUNCHER';

export class LauncherRuns {
  #dir;
  #alive;

  constructor(dir, alive = pidAlive) {
    this.#dir = dir;
    this.#alive = alive;
  }

  // Whether this process runs under an outermost launcher that still lives (a marker left by a dead run is stale).
  nested(env = process.env) {
    const pid = Number(env[LAUNCHER_ENV]);
    return Number.isInteger(pid) && pid > 0 && this.#alive(pid);
  }

  // Counts this pid as a run until the returned function is called. Safe to call twice.
  register(pid) {
    mkdirSync(this.#dir, { recursive: true });
    const file = `${this.#dir}/${pid}.json`;
    writeFileSync(file, `${JSON.stringify({ pid, at: new Date().toISOString() })}\n`);
    return () => rmSync(file, { force: true });
  }

  // The one decision of the share: registers this run and counts the runs alive, both advisory. Any failure to write, read or remove a
  // sidecar leaves this run counted alone (never stops the run); `release` never throws.
  join(pid) {
    let release = () => {};
    try {
      const remove = this.register(pid);
      release = () => {
        try {
          remove();
        } catch {
          // a sidecar left behind is removed by the next count, once this process is gone
        }
      };
      return { runs: Math.max(1, this.count()), release };
    } catch {
      return { runs: 1, release };
    }
  }

  // The runs alive now. A sidecar whose process died is removed.
  count() {
    let names;
    try {
      names = readdirSync(this.#dir).filter((name) => /^\d+\.json$/.test(name));
    } catch {
      return 0;
    }
    return names.filter((name) => {
      if (this.#alive(Number.parseInt(name, 10))) return true;
      rmSync(`${this.#dir}/${name}`, { force: true });
      return false;
    }).length;
  }
}
