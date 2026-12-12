// The runtime's interface to modules and services, read from its two declarations: sdk/sdk.toml (the imports with their
// signatures, the callback types, the machine contract, the result codes, the runtime version) and runtime/core/abi.toml
// (the exports with signatures, the structs with their layout, the constants, the host directory ids). `patchkit gen`
// writes every header and binding from these two files, so a change to the interface is a change to them.
import { parse } from 'smol-toml';

/** One declaration: an item changes as a whole; a list (a struct's fields, an id order) may only grow at its end. */
export type Entry = { kind: 'item'; value: string } | { kind: 'list'; values: string[] };

export interface RuntimeInterface {
  /** `[runtime].version` of sdk/sdk.toml, "MAJOR.MINOR.PATCH". */
  version: string;
  /** Declarations by id ("import:dk_ui_confirm", "struct:DkrtStatus"). */
  entries: Record<string, Entry>;
}

type Table = Record<string, unknown>;

const isTable = (v: unknown): v is Table => typeof v === 'object' && v !== null && !Array.isArray(v);
const tables = (v: unknown): Table[] => (Array.isArray(v) ? v.filter(isTable) : []);
const field = (t: Table, key: string): unknown => t[key];
const nameOf = (t: Table): string => String(t.name);

// Words about a declaration that are not part of it: a change to them changes no module.
const PROSE = new Set(['doc', 'text', 'intro', 'rules', 'desc_doc']);

// A field or entry point line is "<declaration> // doc".
const withoutComment = (line: string): string => line.split(' // ')[0]!.trim();

const itemOf = (t: Table): string =>
  JSON.stringify(
    Object.keys(t)
      .filter((k) => !PROSE.has(k))
      .sort()
      .map((k) => [k, t[k]]),
  );

const add = (out: Record<string, Entry>, id: string, entry: Entry): void => {
  if (id in out) throw new Error(`runtime interface: ${id} is declared twice`);
  out[id] = entry;
};

const addTables = (out: Record<string, Entry>, kind: string, rows: Table[], pick: (t: Table) => Entry): void => {
  for (const t of rows) add(out, `${kind}:${nameOf(t)}`, pick(t));
};

const strings = (v: unknown): string[] => (Array.isArray(v) ? v.map(String) : []);
const lines = (v: unknown): string[] => strings(v).map(withoutComment);

const addCodes = (out: Record<string, Entry>, kind: string, group: unknown): void => {
  if (!isTable(group)) return;
  // The code is the interface; the text is prose.
  for (const [name, row] of Object.entries(group)) {
    add(out, `${kind}:${name}`, { kind: 'item', value: isTable(row) ? String(row.code) : JSON.stringify(row) });
  }
};

/** The interface of one pair of declaration files' text. */
export function readRuntimeInterface(sdkToml: string, abiToml: string): RuntimeInterface {
  const sdk = parse(sdkToml) as Table;
  const abi = parse(abiToml) as Table;
  const out: Record<string, Entry> = {};
  const item = (t: Table): Entry => ({ kind: 'item', value: itemOf(t) });

  addTables(out, 'import', tables(sdk.import), item);
  addTables(out, 'fn', tables(abi.fn), (t) => ({ kind: 'item', value: String(t.sig) }));
  addTables(out, 'const', tables(abi.const), (t) => ({ kind: 'item', value: `${String(t.type)} ${String(t.value)}` }));
  addTables(out, 'struct', tables(abi.struct), (t) => ({ kind: 'list', values: lines(t.fields) }));
  add(out, 'host_dir', { kind: 'list', values: tables(abi.host_dir).map(nameOf) });

  const handle = isTable(sdk.handle) ? sdk.handle : {};
  for (const key of ['types', 'services', 'contexts'])
    add(out, `handle.${key}`, { kind: 'list', values: strings(handle[key]) });
  const callbacks = isTable(handle.callbacks) ? handle.callbacks : {};
  for (const [name, sig] of Object.entries(callbacks))
    add(out, `callback:${name}`, { kind: 'item', value: String(sig) });

  const machine = isTable(sdk.machine) ? sdk.machine : {};
  addTables(out, 'machine.const', tables(machine.consts), (t) => ({ kind: 'item', value: String(t.value) }));
  const machineC = isTable(machine.c) ? machine.c : {};
  for (const key of ['voice_in', 'desc', 'fns'])
    add(out, `machine.${key}`, { kind: 'list', values: lines(machineC[key]) });

  const load = isTable(sdk.load) ? sdk.load : {};
  addCodes(out, 'status', load.status);
  addCodes(out, 'state', load.state);

  const runtime = isTable(sdk.runtime) ? sdk.runtime : {};
  return { version: String(field(runtime, 'version')), entries: out };
}
