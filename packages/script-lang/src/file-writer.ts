/**
 * The bytecode file, the format's writer (`program.rs` of packages/script-vm reads it). All integers big-endian:
 *
 *   header (16): magic, version u8, flags u8 (0), nparams u16, nconsts u16, nfuncs u16, ncode u16 (words), entry u16, nnames u16 (bytes)
 *   functions (4 each): code offset u16 (words, from the start of the code), nparams u8, nregs u8
 *   params (6 each, padded to 4): min i16, max i16, default i16
 *   constants (4 each): i32
 *   code (4 each): one instruction
 *   names: per param, length u8 and its bytes (for the workbench and the device's page; a run reads none)
 */
import type { Compiled } from './emitter/compiled.ts';
import { MAGIC, VERSION } from './gen/isa.ts';

const HEADER = 16;

export function writeFile(program: Compiled): Uint8Array {
  const code = program.fns.flatMap((f) => f.code);
  const names = program.params.flatMap((p) => {
    const bytes = new TextEncoder().encode(p.name);
    return [bytes.length, ...bytes];
  });
  const paramsAt = HEADER + 4 * program.fns.length;
  const constsAt = paramsAt + Math.ceil((program.params.length * 6) / 4) * 4;
  const codeAt = constsAt + 4 * program.consts.length;
  const namesAt = codeAt + 4 * code.length;
  const out = new Uint8Array(namesAt + names.length);
  const view = new DataView(out.buffer);

  out.set([...new TextEncoder().encode(MAGIC), VERSION, 0]);
  const counts = [program.params.length, program.consts.length, program.fns.length, code.length, program.entry];
  [...counts, names.length].forEach((n, i) => view.setUint16(4 + 2 * i, n));
  let offset = 0;
  program.fns.forEach((f, i) => {
    view.setUint16(HEADER + 4 * i, offset);
    view.setUint8(HEADER + 4 * i + 2, f.nparams);
    view.setUint8(HEADER + 4 * i + 3, f.nregs);
    offset += f.code.length;
  });
  program.params.forEach((p, i) => {
    [p.min, p.max, p.def].forEach((v, k) => view.setInt16(paramsAt + 6 * i + 2 * k, v));
  });
  program.consts.forEach((k, i) => view.setInt32(constsAt + 4 * i, k));
  code.forEach((w, i) => view.setUint32(codeAt + 4 * i, w));
  out.set(names, namesAt);
  return out;
}
