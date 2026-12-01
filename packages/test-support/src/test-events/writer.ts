import { appendFileSync, mkdirSync, renameSync, statSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

export const ROTATE_BYTES = 50 * 1024 * 1024;

/** The file operations the writer uses, so a test gives fakes. */
export interface WriterFs {
  append(file: string, text: string): void;
  mkdir(dir: string): void;
  rename(from: string, to: string): void;
  size(file: string): number;
  /** Replaces a file's content (the progress file). */
  put(file: string, text: string): void;
}

export const realFs: WriterFs = {
  append: (file, text) => appendFileSync(file, text),
  mkdir: (dir) => void mkdirSync(dir, { recursive: true }),
  rename: renameSync,
  put: (file, text) => {
    writeFileSync(`${file}.tmp`, text);
    renameSync(`${file}.tmp`, file);
  },
  size: (file) => {
    try {
      return statSync(file).size;
    } catch {
      return 0;
    }
  },
};

/** JSON.stringify that survives BigInt (as a string) and circular references (as "[Circular]"). */
export function safeStringify(value: unknown): string {
  const seen = new WeakSet<object>();
  return JSON.stringify(value, (_key, v: unknown) => {
    if (typeof v === 'bigint') return v.toString();
    if (typeof v === 'object' && v !== null) {
      if (seen.has(v)) return '[Circular]';
      seen.add(v);
    }
    return v;
  });
}

/** Appends one JSON line per record (one append call each); past `rotateBytes` the file moves to `<file>.1`. */
export class EventWriter {
  readonly file: string;
  #io: WriterFs;
  #rotateBytes: number;
  #size: number | undefined;

  constructor(file: string, io: WriterFs = realFs, rotateBytes = ROTATE_BYTES) {
    this.file = file;
    this.#io = io;
    this.#rotateBytes = rotateBytes;
  }

  /** Replaces the small progress file next to the log (a failure is dropped like a write error). */
  putProgress(file: string, progress: object): void {
    try {
      this.#io.mkdir(dirname(file));
      this.#io.put(file, safeStringify(progress));
    } catch {
      // observation only
    }
  }

  write(record: object): void {
    try {
      const line = `${safeStringify(record)}\n`;
      const bytes = Buffer.byteLength(line);
      if (this.#size === undefined) {
        this.#io.mkdir(dirname(this.file));
        this.#size = this.#io.size(this.file);
      }
      if (this.#size > 0 && this.#size + bytes > this.#rotateBytes) {
        this.#io.rename(this.file, `${this.file}.1`);
        this.#size = 0;
      }
      this.#io.append(this.file, line);
      this.#size += bytes;
    } catch {
      // Observation only: a full disk or a missing directory never fails a test run.
    }
  }
}

/** One log per writer process: `<run dir>/tests-<pid>.jsonl` when a run dir is known, else `<root>/out/test-events/<pid>.jsonl`. */
export function eventsFile(env: Record<string, string | undefined>, root: string, pid: number): string {
  return env.DIGI_RUN_DIR ? `${env.DIGI_RUN_DIR}/tests-${pid}.jsonl` : `${root}/out/test-events/${pid}.jsonl`;
}

/** The writer's progress file in the run dir (`progress-<pid>.json`); undefined without a run dir: only a launcher run is watched. */
export function progressFile(env: Record<string, string | undefined>, pid: number): string | undefined {
  return env.DIGI_RUN_DIR ? `${env.DIGI_RUN_DIR}/progress-${pid}.json` : undefined;
}
