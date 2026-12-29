// The runtime's interface to modules and services, read from its two declarations: sdk/decl (the imports with their
// signatures, the callback types, the machine contract, the result codes, the runtime version) and runtime/core/abi.toml
// (the exports with signatures, the structs with their layout, the constants, the host directory ids). `patchkit gen`
// writes every header and binding from these two files, so a change to the interface is a change to them.
//
// A declaration is compared whole: every key but the prose keys below. An unknown new key is a change. A struct
// carries no marker that says it is allocated by the runtime and reached by pointer only, so every struct change,
// growth included, is breaking (the caller or an embedding struct may own the memory).
import { parse } from 'smol-toml';
import { isTable, readSdk, tables, type SdkSource, type Table } from './sdk-decl.ts';

/** One declaration: an item changes as a whole; a list (the host directory ids, the handle names) may grow at its end. */
export type Entry = { kind: 'item'; value: string } | { kind: 'list'; values: string[] };

export interface RuntimeInterface {
  /** `[runtime].version` of sdk/decl, "MAJOR.MINOR.PATCH". */
  version: string;
  /** Declarations by id ("import:dk_ui_confirm", "struct:DkrtStatus"). */
  entries: Record<string, Entry>;
  /** The structs each struct embeds by value, by id: a change to the embedded one changes the layout of the embedding one. */
  embeds: Record<string, string[]>;
  /**
   * The lists whose position is part of the ABI, by name, each the ids in declaration order. The optional imports (`requires`) are
   * indexed by position: `optional_links!` (the extern list and `ADDRESSES`) and `optional_imports!` (the stub table) are generated
   * in sdk.toml order, so a module built against one order reads the wrong slot under another. The imports of the runtime's own
   * table and the provided imports are matched by name (`names_match`, the name-hash header table), so their order is not ABI.
   */
  orders: Record<string, string[]>;
}

// The keys that are words about a declaration, not part of it, and `since` (the runtime version that added an import:
// a release raises it, and no existing consumer reads it), and the header words of an import (`params`, `returns`, `example`). Every other key counts.
const PROSE = new Set(['doc', 'text', 'note', 'intro', 'rules', 'desc_doc', 'since', 'params', 'returns', 'example']);

// A field or entry point line is "<declaration> // doc".
const withoutComment = (line: string): string => line.split(' // ')[0]!.trim();

/** A table whole as text: sorted keys, prose keys dropped, `fields` and `fns` lines without their comments. */
const itemOf = (t: Table): string =>
  JSON.stringify(
    Object.keys(t)
      .filter((k) => !PROSE.has(k))
      .toSorted()
      .map((k) => [k, k === 'fields' || k === 'fns' ? lines(t[k]) : t[k]]),
  );

const strings = (v: unknown): string[] => (Array.isArray(v) ? v.map(String) : []);
const lines = (v: unknown): string[] => strings(v).map(withoutComment);

const add = (out: Record<string, Entry>, id: string, entry: Entry): void => {
  if (id in out) throw new Error(`runtime interface: ${id} is declared twice`);
  out[id] = entry;
};

const addTables = (out: Record<string, Entry>, kind: string, rows: Table[]): void => {
  for (const t of rows) add(out, `${kind}:${String(t.name)}`, { kind: 'item', value: itemOf(t) });
};

const addCodes = (out: Record<string, Entry>, kind: string, group: unknown): void => {
  if (!isTable(group)) return;
  // The code is the interface; the text is prose.
  for (const [name, row] of Object.entries(group)) {
    add(out, `${kind}:${name}`, { kind: 'item', value: isTable(row) ? itemOf(row) : JSON.stringify(row) });
  }
};

/** The structs a struct's fields embed by value: a field's type is the words before its name, without `*`. */
function embedsOf(structs: Table[]): Record<string, string[]> {
  const names = new Set(structs.map((t) => String(t.name)));
  const out: Record<string, string[]> = {};
  for (const t of structs) {
    const found = new Set<string>();
    for (const line of lines(t.fields)) {
      const decl = line.replace(/\[.*$/, '').trim();
      const word = decl.replace(/^const\s+/, '').split(/\s+/)[0] ?? '';
      if (!decl.includes('*') && names.has(word)) found.add(`struct:${word}`);
    }
    out[`struct:${String(t.name)}`] = [...found].toSorted();
  }
  return out;
}

/** The interface of one pair of declaration files' text. */
export function readRuntimeInterface(sdkSource: SdkSource, abiToml: string): RuntimeInterface {
  const sdk = readSdk(sdkSource);
  const abi = parse(abiToml) as Table;
  const out: Record<string, Entry> = {};

  // An import's `at` says where the runtime's function is, which no consumer sees. (The `at` of an abi.toml entry is part of it.)
  const imports = tables(sdk.import).map((t) => Object.fromEntries(Object.entries(t).filter(([k]) => k !== 'at')));
  addTables(out, 'import', imports);
  addTables(out, 'fn', tables(abi.fn));
  addTables(out, 'const', tables(abi.const));
  addTables(out, 'struct', tables(abi.struct));
  add(out, 'host_dir', { kind: 'list', values: tables(abi.host_dir).map(itemOf) });

  const handle = isTable(sdk.handle) ? sdk.handle : {};
  for (const key of ['types', 'services', 'contexts'])
    add(out, `handle.${key}`, { kind: 'list', values: strings(handle[key]) });
  const callbacks = isTable(handle.callbacks) ? handle.callbacks : {};
  for (const [name, sig] of Object.entries(callbacks))
    add(out, `callback:${name}`, { kind: 'item', value: String(sig) });

  // The machine contract: a module builds `desc` and exports the entry points; the runtime fills `voice_in`. Whole, all items.
  const machine = isTable(sdk.machine) ? sdk.machine : {};
  addTables(out, 'machine.const', tables(machine.consts));
  for (const key of ['voice_in', 'desc'])
    add(out, `machine.${key}`, { kind: 'item', value: JSON.stringify(strings(machine[key])) });
  const machineC = isTable(machine.c) ? machine.c : {};
  add(out, 'machine.c', { kind: 'item', value: itemOf(machineC) });

  const load = isTable(sdk.load) ? sdk.load : {};
  addCodes(out, 'status', load.status);
  addCodes(out, 'state', load.state);

  const runtime = isTable(sdk.runtime) ? sdk.runtime : {};
  const optional = tables(sdk.import)
    .filter((i) => i.requires !== undefined)
    .map((i) => `import:${String(i.name)}`);
  return {
    version: String(runtime.version),
    entries: out,
    embeds: embedsOf(tables(abi.struct)),
    orders: { 'optional imports': optional },
  };
}
