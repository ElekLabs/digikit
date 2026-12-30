// The JavaScript side of the interpreter's wasm build. packages/script-vm/wasm/src/lib.rs describes its buffer.
import { ERRORS } from './gen/errors.ts';
import { MASK_BYTES, MAX_BYTES, MAX_LIST, MAX_PARAMS } from './gen/limits.ts';

/** null for success, else why the interpreter refused; a number it does not have is a fault of the build, never a success. */
export function refusal(code: number): string | null {
  if (code === 0) return null;
  const error = ERRORS[code];
  if (error === undefined) throw new Error(`script-vm: unknown error code ${code}`);
  return error;
}

export interface Run {
  pass: number;
  length: number;
  track?: number;
  params?: number[];
  /** steps as a string of `x` and `.` */
  trigs?: string;
  previous?: string;
}

interface Exports {
  memory: WebAssembly.Memory;
  sv_io(): number;
  sv_load(length: number): number;
  sv_run(pass: number, length: number, track: number, params: number): number;
}

/** The step mask of a string of `x` and `.`: bit `step % 8` of byte `step / 8`. */
export const maskOf = (steps = ''): Uint8Array => {
  const mask = new Uint8Array(MASK_BYTES);
  [...steps].forEach((c, s) => {
    if (c === 'x') mask[s >> 3]! |= 1 << (s & 7);
  });
  return mask;
};

export type ScriptVm = Awaited<ReturnType<typeof scriptVm>>;

/** One interpreter in its own wasm instance, from the bytes of the module. */
export async function scriptVm(wasm: BufferSource) {
  const { instance } = await WebAssembly.instantiate(wasm);
  const vm = instance.exports as unknown as Exports;
  // the first call allocates the interpreter and grows the memory, which detaches the old buffer: take the pointer before the buffer
  const io = () => {
    const at = vm.sv_io();
    return new Uint8Array(vm.memory.buffer, at, MAX_BYTES);
  };
  return {
    /** null, or why the file was refused */
    load(bytes: Uint8Array): string | null {
      // checked here: a longer file does not fit the interpreter's buffer
      if (bytes.length > MAX_BYTES) return 'bad-file';
      io().set(bytes);
      return refusal(vm.sv_load(bytes.length));
    },
    /** Throws a RangeError for a length no track has. */
    run({ pass, length, track = 0, params = [], trigs, previous }: Run): { steps: string } | { error: string } {
      if (!Number.isInteger(length) || length < 1 || length > MAX_LIST) {
        throw new RangeError(`a track has 1 to ${MAX_LIST} steps, not ${length}`);
      }
      const buffer = io();
      const view = new DataView(buffer.buffer, buffer.byteOffset, buffer.byteLength);
      for (let i = 0; i < MAX_PARAMS; i++) view.setInt32(4 * i, params[i] ?? 0, true);
      buffer.set(maskOf(trigs), 4 * MAX_PARAMS);
      buffer.set(maskOf(previous), 4 * MAX_PARAMS + MASK_BYTES);
      const error = refusal(vm.sv_run(pass, length, track, params.length));
      if (error !== null) return { error };
      const out = io();
      return { steps: Array.from({ length }, (_, s) => ((out[s >> 3]! >> (s & 7)) & 1 ? 'x' : '.')).join('') };
    },
  };
}
