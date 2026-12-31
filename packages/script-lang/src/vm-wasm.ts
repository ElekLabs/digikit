/**
 * The wasm build of the interpreter, as bytes in the bundle. Nx target `script-vm-wasm:wasm` makes the file.
 * The index does not export this, because the compiler needs no built file.
 */
// a program with another tsconfig needs this type too
// oxlint-disable-next-line typescript/triple-slash-reference
/// <reference path="./inline.d.ts" />
import dataUrl from '../../../dist/script-vm-wasm/wasm32-unknown-unknown/release/script_vm_wasm.wasm?url&inline';

export function scriptVmWasm(): Uint8Array<ArrayBuffer> {
  return Uint8Array.from(atob(dataUrl.slice(dataUrl.indexOf(',') + 1)), (c) => c.charCodeAt(0));
}
