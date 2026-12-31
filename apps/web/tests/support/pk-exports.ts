// The raw exports of patchkit.wasm (`pk_*`), for the tests that call them without a driver.
import { readFileSync } from 'node:fs';

/** The exports of patchkit.wasm that these tests call: offsets and lengths in, a status or an offset out. */
interface PkExports {
  memory: WebAssembly.Memory;
  pk_alloc(len: number): number;
  pk_apply(...args: number[]): number;
  pk_verify(...args: number[]): number;
  pk_dkmod_read(...args: number[]): number;
  pk_dkmod_page(...args: number[]): number;
  pk_sharc_object(...args: number[]): number;
  pk_err_ptr(): number;
  pk_err_len(): number;
  pk_out_ptr(): number;
  pk_out_len(): number;
  pk_plan_ptr(): number;
  pk_plan_len(): number;
}

/** The exports as `PkExports`: each name is checked once, so a missing one fails here and by name. */
function pkExports(raw: WebAssembly.Exports): PkExports {
  const fn = (name: string) => {
    const f = raw[name];
    if (typeof f !== 'function') throw new Error(`${name}: patchkit.wasm has no such export`);
    return (...args: number[]): number => Number(Reflect.apply(f, undefined, args));
  };
  const memory = raw.memory;
  if (!(memory instanceof WebAssembly.Memory)) throw new Error('patchkit.wasm exports no memory');
  return {
    memory,
    pk_alloc: fn('pk_alloc'),
    pk_apply: fn('pk_apply'),
    pk_verify: fn('pk_verify'),
    pk_dkmod_read: fn('pk_dkmod_read'),
    pk_dkmod_page: fn('pk_dkmod_page'),
    pk_sharc_object: fn('pk_sharc_object'),
    pk_err_ptr: fn('pk_err_ptr'),
    pk_err_len: fn('pk_err_len'),
    pk_out_ptr: fn('pk_out_ptr'),
    pk_out_len: fn('pk_out_len'),
    pk_plan_ptr: fn('pk_plan_ptr'),
    pk_plan_len: fn('pk_plan_len'),
  };
}

/** The raw exports of patchkit.wasm (`pk_*`), with the helpers that pass bytes in and read results out. */
export async function load(wasmPath: string) {
  const { instance } = await WebAssembly.instantiate(new Uint8Array(readFileSync(wasmPath)), {});
  const x = pkExports(instance.exports);
  const put = (bytes: ArrayLike<number>): [number, number] => {
    const p = x.pk_alloc(bytes.length);
    new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
    return [p, bytes.length];
  };
  const get = (ptr: () => number, len: () => number) => new Uint8Array(x.memory.buffer.slice(ptr(), ptr() + len()));
  const text = (ptr: () => number, len: () => number) => new TextDecoder().decode(get(ptr, len));
  return { x, put, get, text };
}
