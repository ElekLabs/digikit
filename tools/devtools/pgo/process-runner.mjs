// Runs the commands of a training (cargo, the workload, llvm-profdata, the Python seams): synchronously, in the repository, with the output returned.
// A command with a `label` is heavy work and holds a shared slot of the machine-wide build lock (tools/nx/bench-lock.mjs decides whether one is needed).
export class ProcessRunner {
  #root;
  #env;
  #spawn;
  #lock;

  /**
   * @param {{ root: string, env: Record<string, string | undefined>, spawn: typeof import('node:child_process').spawnSync,
   *   lock: (mode: 'build', label: string, command: string[], env: object) => string[] | undefined }} options  `lock`: wraps a command in the build lock, or undefined when none is needed
   */
  constructor({ root, env, spawn, lock }) {
    this.#root = root;
    this.#env = env;
    this.#spawn = spawn;
    this.#lock = lock;
  }

  /** @returns {{ status: number | null, stdout: string, stderr: string }} */
  run(argv, { env = this.#env, label } = {}) {
    const command = (label && this.#lock('build', label, argv, env)) || argv;
    const done = this.#spawn(command[0], command.slice(1), {
      cwd: this.#root,
      env,
      encoding: 'utf8',
      maxBuffer: 1 << 30,
    });
    return {
      status: done.status,
      stdout: done.stdout ?? '',
      stderr: done.stderr ?? (done.error ? String(done.error.message) : ''),
    };
  }
}
