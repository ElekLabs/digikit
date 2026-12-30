// Whether the import order of sdk/decl keeps what a shipped call relies on. The optional imports (`requires`) reach the
// system package from the resident core by position, in an array at the start of its group: their number and order stay
// those of the base. The names `imports/order.toml` records keep their order, and nothing comes between them. Only a new
// `RESIDENT_MAJOR` frees either, since only that makes a flashed core and a package of another layout refuse each other
// (the runtime version does not: stage 1 accepts a package by the resident table's version).
import { parse } from 'smol-toml';
import { IMPORT_ORDER, readSdk, tables, type SdkSource } from './sdk-decl.ts';

export interface ImportOrder {
  /** `RESIDENT_MAJOR` of the resident table. */
  residentMajor: number;
  /** The list of `imports/order.toml`. */
  written: string[];
  /** Every declared import, and the optional ones, both in table order. */
  declared: string[];
  optional: string[];
}

/** The file that holds `RESIDENT_MAJOR`, relative to the repository root. */
export const RESIDENT_TABLE = 'runtime/core/abi/src/resident/table.rs';

/** `RESIDENT_MAJOR` of the text of `RESIDENT_TABLE`. */
export function residentMajor(table: string): number {
  const found = /^pub const RESIDENT_MAJOR: u16 = (\d+);/m.exec(table);
  if (!found) throw new Error(`${RESIDENT_TABLE}: no RESIDENT_MAJOR`);
  return Number(found[1]);
}

export function readImportOrder(source: Exclude<SdkSource, string>, table: string): ImportOrder {
  const sdk = readSdk(source);
  const imports = tables(sdk.import);
  return {
    residentMajor: residentMajor(table),
    written: (parse(source[IMPORT_ORDER] ?? 'order = []') as { order: string[] }).order,
    declared: imports.map((i) => String(i.name)),
    optional: imports.filter((i) => i.requires !== undefined).map((i) => String(i.name)),
  };
}

/** What `head` breaks of the order of `base`, as messages; none when it only adds what no position depends on. */
export function orderRefusals(base: ImportOrder, head: ImportOrder): string[] {
  if (base.residentMajor !== head.residentMajor) return [];
  const out: string[] = [];
  // a removed call leaves the list (its removal is the version rules' matter); what stays comes first and in order
  const declared = new Set(head.declared);
  const kept = base.written.filter((n) => declared.has(n));
  const moved = kept.find((n, i) => head.written[i] !== n);
  if (moved !== undefined)
    out.push(
      `${IMPORT_ORDER}: ${moved} is not at its place: the recorded names keep their order, and a new one goes behind`,
    );
  const at = Math.max(base.optional.length, head.optional.length);
  const differs = Array.from({ length: at }, (_, i) => i).find((i) => base.optional[i] !== head.optional[i]);
  if (differs !== undefined)
    out.push(
      `the optional imports changed at place ${differs} (${base.optional.length} at the base, ${head.optional.length} now; ` +
        `${base.optional[differs] ?? 'none'} to ${head.optional[differs] ?? 'none'}). The resident core gives them by position: ` +
        `an added, removed or moved optional call needs a new RESIDENT_MAJOR (${RESIDENT_TABLE}) and with it a flash`,
    );
  return out;
}
