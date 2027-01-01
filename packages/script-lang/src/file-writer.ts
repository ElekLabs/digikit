/**
 * Writes the bytecode file. `program.rs` of packages/script-vm reads it. Integers are big-endian:
 *
 *   header (16): magic, version u8, flags u8 (0), nparams u16, nconsts u16, nfuncs u16, ncode u16 (words), entry
 *   u16, ntext u16 (bytes)
 *   functions (4 each): code offset u16 (words, from the start of the code), nparams u8, nregs u8
 *   params (6 each, padded to 4): min i16, max i16, default i16
 *   constants (4 each): i32
 *   code (4 each): one instruction
 *   text, for a list of scripts (a run does not read it): the description, then for each param its name, the number
 *   of its choices u8 (0: a number) and the choices. Each string ends with a zero byte.
 */
import type { Compiled } from './emitter/compiled.ts';
import { MAGIC, VERSION } from './gen/isa.ts';

const HEADER = 16;

export function writeFile(program: Compiled): Uint8Array {
  const code = program.fns.flatMap((f) => f.code);
  const string = (value: string) => [...new TextEncoder().encode(value), 0];
  const text = [
    ...string(program.description),
    ...program.params.flatMap((p) => [...string(p.name), p.choices?.length ?? 0, ...(p.choices ?? []).flatMap(string)]),
  ];
  const paramsAt = HEADER + 4 * program.fns.length;
  const constsAt = paramsAt + Math.ceil((program.params.length * 6) / 4) * 4;
  const codeAt = constsAt + 4 * program.consts.length;
  const textAt = codeAt + 4 * code.length;
  const out = new Uint8Array(textAt + text.length);
  const view = new DataView(out.buffer);

  out.set([...new TextEncoder().encode(MAGIC), VERSION, 0]);
  const counts = [program.params.length, program.consts.length, program.fns.length, code.length, program.entry];
  [...counts, text.length].forEach((n, i) => view.setUint16(4 + 2 * i, n));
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
  out.set(text, textAt);
  return out;
}
