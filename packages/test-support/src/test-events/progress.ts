/** What a running task process tells the live view: a small file rewritten in place, so no log is tailed. */
export interface ProgressFile {
  v: 1;
  run: string;
  task?: string;
  /** Sum of the test counts of the files this process collected. */
  n: number;
  /** Finished tests. */
  done: number;
  /** The test that began last without a result yet. */
  open?: { file: string; name: string; at: number };
  /** The last finished test. */
  last?: { file: string; name: string; end: number };
  updated: number;
}

const keyOf = (file: string, name: string) => `${file}\0${name}`;

/** Counts one process's plan, started and finished tests (pure bookkeeping for the progress file). */
export class ProgressTracker {
  #plans = new Map<string, number>();
  #started: { file: string; name: string; at: number }[] = [];
  #finished = new Set<string>();
  #done = 0;
  #last: ProgressFile['last'];

  readonly #run: string;
  readonly #task: string | undefined;

  constructor(run: string, task?: string) {
    this.#run = run;
    this.#task = task;
  }

  plan(file: string, total: number): void {
    this.#plans.set(file, total);
  }

  start(file: string, name: string, at: number): void {
    this.#started.push({ file, name, at });
  }

  finish(file: string, name: string, end: number): void {
    this.#finished.add(keyOf(file, name));
    this.#done += 1;
    this.#last = { file, name, end };
    this.#started = this.#started.filter((s) => keyOf(s.file, s.name) !== keyOf(file, name));
  }

  snapshot(now: number): ProgressFile {
    const open = this.#started.at(-1);
    return {
      v: 1,
      run: this.#run,
      ...(this.#task ? { task: this.#task } : {}),
      n: [...this.#plans.values()].reduce((a, b) => a + b, 0),
      done: this.#done,
      ...(open ? { open } : {}),
      ...(this.#last ? { last: this.#last } : {}),
      updated: now,
    };
  }
}
