// The raw coverage files that `DIGI_COVERAGE=1` device runs write (tests/regression/runtime/coverage-recorder.ts), and the format they are in.
// The recorder dumps facts and resolves nothing; everything that turns them into functions, modules and lines is in this directory (resolve.ts).
import fs from 'node:fs';
import path from 'node:path';

/** `schema` of a raw file. Bump it with the recorder (it is the other copy of this format: the recorder is a test-side file and imports nothing from here). */
export const RAW_SCHEMA = 'dk.coverage-raw/1';

/** The module of a function that no module map names: the resident runtime of the image (the ship map). */
export const RUNTIME_MODULE = 'runtime';

/** The window of one load generation (one installed runtime) of a case. */
export interface RawWindow {
  generation: number;
  /** The window of the running runtime at the case end; the others are runtimes a reload replaced. */
  current: boolean;
  /** The addresses of the instructions that ran, ascending, delta coded (the first is the address itself). */
  hits: number[];
  /**
   * The raw memory the load table is decoded from, read while the runtime of this generation ran (a step that takes a module out of the table reads it first,
   * and the case end reads it last): symbol to hex bytes, one object per distinct read. Missing: no table was read for it.
   */
  snapshots?: Record<string, string>[];
}

/** One test's window as the recorder wrote it. */
export interface RawCase {
  schema: typeof RAW_SCHEMA;
  device: string;
  /** The test file (the stem of the file name). */
  file: string;
  test: string;
  /** `Session.loadResult.start_used`: a restored boot skips the runtime's init, which would show as never hit. */
  start_used: string;
  image: {
    /** The sha256 of the image the case ran on. */
    syx_sha256: string;
    /** The ship map of that image (`<image>.addrmap.json`), written beside the raw files from the daemon's `runtime.maps`. */
    ship_map: string;
    /** `runtime.maps` `matches`: false when the modules on disk gave other bytes than the running image, so the names may be wrong. */
    maps_match: boolean;
  };
  windows: RawWindow[];
}

export const decodeAddresses = (deltas: readonly number[]): number[] => {
  let at = 0;
  return deltas.map((d) => (at += d));
};

/** A raw file found under `dirs`, with the directory it lies in (the ship map is beside it). */
export interface RawFile {
  file: string;
  raw: RawCase;
}

function* walk(dir: string): Generator<string> {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* walk(p);
    else yield p;
  }
}

export function readRawFiles(dirs: string[]): RawFile[] {
  const found: RawFile[] = [];
  for (const dir of dirs)
    for (const file of walk(dir))
      if (file.endsWith('.raw.json')) {
        const raw = JSON.parse(fs.readFileSync(file, 'utf8')) as RawCase;
        if (raw.schema === RAW_SCHEMA) found.push({ file, raw });
      }
  return found;
}
