// Whether the import order of sdk/decl keeps what a shipped call relies on. The optional imports (`requires`) reach the
// system package from the resident core by position, so their order at the base stays the start of the order at the head.
// The names `imports/order.toml` records keep their order, and nothing comes between them. A new MINOR (or MAJOR) of the
// runtime rebuilds everything that reads the tables, so it frees both.
import { parse } from 'smol-toml';
import { IMPORT_ORDER, readSdk, tables, type SdkSource, type Table } from './sdk-decl.ts';

export interface ImportOrder {
  /** `[runtime].version`. */
  version: string;
  /** The list of `imports/order.toml`. */
  written: string[];
  /** Every declared import, and the optional ones, both in table order. */
  declared: string[];
  optional: string[];
}

export function readImportOrder(source: Exclude<SdkSource, string>): ImportOrder {
  const sdk = readSdk(source);
  const imports = tables(sdk.import);
  return {
    version: String((sdk.runtime as Table).version),
    written: (parse(source[IMPORT_ORDER] ?? 'order = []') as { order: string[] }).order,
    declared: imports.map((i) => String(i.name)),
    optional: imports.filter((i) => i.requires !== undefined).map((i) => String(i.name)),
  };
}

const minor = (version: string): string => version.split('.').slice(0, 2).join('.');

/** What `head` breaks of the order of `base`, as messages; none when it only adds behind. */
export function orderRefusals(base: ImportOrder, head: ImportOrder): string[] {
  if (minor(base.version) !== minor(head.version)) return [];
  const out: string[] = [];
  // a removed call leaves the list (its removal is the version rules' matter); what stays comes first and in order
  const declared = new Set(head.declared);
  const kept = base.written.filter((n) => declared.has(n));
  const moved = kept.find((n, i) => head.written[i] !== n);
  if (moved !== undefined)
    out.push(
      `${IMPORT_ORDER}: ${moved} is not at its place: the recorded names keep their order, and a new one goes behind`,
    );
  const lost = base.optional.find((n, i) => head.optional[i] !== n);
  if (lost !== undefined)
    out.push(`optional import ${lost} moved or was removed: the resident core gives these by position`);
  return out;
}
