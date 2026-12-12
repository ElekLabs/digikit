// The one reader of sdk/sdk.toml: its text to tables. The runtime interface (runtime-interface.ts) and the service
// surfaces (service-surface.ts) read their parts of it through this file.
import { parse } from 'smol-toml';

export type Table = Record<string, unknown>;

export const isTable = (v: unknown): v is Table => typeof v === 'object' && v !== null && !Array.isArray(v);
export const tables = (v: unknown): Table[] => (Array.isArray(v) ? v.filter(isTable) : []);

/** The parsed file. */
export const readSdk = (text: string): Table => parse(text) as Table;

/** The `[[import]]` tables the service provides (`provided = true`). */
export const providedImports = (sdk: Table, service: string): Table[] =>
  tables(sdk.import).filter((i) => i.provided === true && i.service === service);
