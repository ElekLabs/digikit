// Runs the commands of a training (cargo, the workload, llvm-profdata, the Python seams) in the repository.
//   run     short commands: synchronous, the output returned
//   stream  long commands (builds, the workload): asynchronous; every output line goes to the progress sink as it appears, and the whole output is
//           still returned for the checks that read it (cargo's JSON messages, a printed path, the tail of a failure)
// A command with a `label` is heavy work and holds a shared slot of the machine-wide build lock (tools/nx/bench-lock.mjs decides whether one is needed).
export class ProcessRunner {
  #root;
  #env;
  #spawn;
  #start;
  #lock;
  #progress;

  /**
   * @param {{ root: string, env: Record<string, string | undefined>, spawn: typeof import('node:child_process').spawnSync,
   *   start: typeof import('node:child_process').spawn, progress: (line: string) => void,
   *   lock: (mode: 'build', label: string, command: string[], env: object) => string[] | undefined }} options
   *   `lock`: wraps a command in the build lock, or undefined when none is needed; `progress`: the sink of the lines of a streamed command
   */
  constructor({ root, env, spawn, start, lock, progress }) {
    this.#root = root;
    this.#env = env;
    this.#spawn = spawn;
    this.#start = start;
    this.#lock = lock;
    this.#progress = progress;
  }

  #command(argv, env, label) {
    return (label && this.#lock('build', label, argv, env)) || argv;
  }

  /** @returns {{ status: number | null, stdout: string, stderr: string }} */
  run(argv, { env = this.#env, label } = {}) {
    const command = this.#command(argv, env, label);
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

  /**
   * Run a long command, forwarding its lines to the progress sink.
   * @param {string[]} argv
   * @param {{ env?: object, label?: string, echo?: 'stderr' | 'both' }} [options]  `echo`: which streams go to the sink (default stderr: stdout often
   *   carries the data the caller reads, such as cargo's JSON messages)
   * @returns {Promise<{ status: number | null, stdout: string, stderr: string }>}
   */
  stream(argv, { env = this.#env, label, echo = 'stderr' } = {}) {
    const command = this.#command(argv, env, label);
    return new Promise((resolve) => {
      const child = this.#start(command[0], command.slice(1), {
        cwd: this.#root,
        env,
        stdio: ['ignore', 'pipe', 'pipe'],
      });
      const text = { stdout: '', stderr: '' };
      const forward = (name) => {
        let pending = '';
        child[name].setEncoding('utf8');
        child[name].on('data', (chunk) => {
          text[name] += chunk;
          if (name === 'stdout' && echo !== 'both') return;
          const lines = (pending + chunk).split(/\r?\n|\r/);
          pending = lines.pop();
          for (const line of lines) if (line) this.#progress(line);
        });
        child[name].on('end', () => {
          if (pending) this.#progress(pending);
        });
      };
      forward('stdout');
      forward('stderr');
      child.on('error', (error) =>
        resolve({ status: null, stdout: text.stdout, stderr: `${text.stderr}${error.message}` }),
      );
      child.on('close', (status) => resolve({ status, stdout: text.stdout, stderr: text.stderr }));
    });
  }
}
