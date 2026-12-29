// A stand-in for the header decoder (`HeaderReader`, really patchkit.wasm) in the tests of the workbench logic. A test builds a file with a name and says what its
// header decodes to (`add`); the stand-in finds it by the module name at header 0x40 and the 16 bytes at 0x70 (`salt`: two files of one name that differ). The decoding itself is Rust, proved on real packed files
// (packages/patchkit header_decode tests, `*.wasm.test.ts`); these tests prove what the workbench does with a decoded header.
import type { DecodedHeader, HeaderReader, HeaderTable } from './header-reader.ts';

const NAME_AT = 0x40;
const NAME_BYTES = 32;
const SALT_AT = 0x70;
const SALT_BYTES = 16;

/** What a test says of a file: every field has a default (a module of the machines group with an empty table). */
export type FakeHeader = Partial<Omit<DecodedHeader, 'name' | 'table'>> & { table?: Partial<HeaderTable> | null };

/** The name field of a header: 32 bytes at most, up to the first NUL, as the real decoder reads it. */
const nameOf = (bytes: Uint8Array): string => {
  const raw = bytes.subarray(NAME_AT, NAME_AT + NAME_BYTES);
  const end = raw.indexOf(0);
  return new TextDecoder().decode(end < 0 ? raw : raw.subarray(0, end));
};

/** What tells two fake files apart: the name and the salt bytes. */
const keyOf = (bytes: Uint8Array): string =>
  `${nameOf(bytes)}:${bytes.subarray(SALT_AT, SALT_AT + SALT_BYTES).join(',')}`;

const word = (b: Uint8Array, at: number): number =>
  b.length < at + 4 ? 0 : new DataView(b.buffer, b.byteOffset, b.length).getUint32(at);

const emptyTable = (): HeaderTable => ({
  version: 4,
  needs: [],
  platformNeeds: [],
  claims: [],
  groups: [],
  provides: [],
  resources: [],
  labels: [],
  fw: null,
});

/**
 * `plain` decodes any file that starts with the magic "DKMF" without being told (name, role, version and size from the fixed header; a module of the Tools group with an
 * empty table); a file declared with `add` decodes as declared. The default is to know only what was declared.
 */
export class FakeHeaders implements HeaderReader {
  private byFile = new Map<string, FakeHeader>();

  private readonly plain: boolean;
  constructor(plain = false) {
    this.plain = plain;
  }

  /** Declares what the header of `bytes` decodes to; the last call for the same name and salt wins. */
  add(bytes: Uint8Array, header: FakeHeader = {}): void {
    this.byFile.set(keyOf(bytes), header);
  }

  /** Declares the header of `to` as that of `from` with the fields of `patch` changed (a table field replaces the table's own). */
  derive(from: Uint8Array, to: Uint8Array, patch: FakeHeader): void {
    const was = this.byFile.get(keyOf(from)) ?? {};
    this.byFile.set(keyOf(to), {
      ...was,
      ...patch,
      table: patch.table === undefined ? was.table : patch.table === null ? null : { ...was.table, ...patch.table },
    });
  }

  header(bytes: Uint8Array): DecodedHeader | null {
    const name = nameOf(bytes);
    const h = this.byFile.get(keyOf(bytes)) ?? (this.plain && bytes[0] === 0x44 && bytes[1] === 0x4b ? {} : undefined);
    if (!h) return null;
    const table = h.table === null ? null : { ...emptyTable(), ...h.table };
    return {
      name,
      role: h.role ?? (this.plain ? word(bytes, 0x38) : 0),
      runtime: h.runtime ?? 0,
      version: h.version ?? (this.plain ? word(bytes, 0x34) : 0),
      size: h.size ?? (this.plain ? word(bytes, 8) : bytes.length),
      abi: h.abi ?? 0,
      group: table ? (h.group ?? 'Tools') : null,
      table,
      tableError: table ? null : (h.tableError ?? 'no header table of this runtime'),
    };
  }
}
