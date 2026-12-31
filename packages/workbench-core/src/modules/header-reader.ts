// The decoded header of a .dkm, .dks or port file, as `pk_decode_header` of patchkit.wasm (packages/patchkit-module/src/header_decode.rs) gives it. The format
// is read once, in Rust (packages/dkheader); the workbench has no reader of the header table of its own: everything here is a type and a seam a fake can stand in for.
import type { Group } from './module-path.ts';

/** The decoded header table. Hashes are the 32-bit name hashes of the format. */
export interface HeaderTable {
  version: number;
  /** [name hash, minimum version, hard] of the service needs. */
  needs: [number, number, boolean][];
  /** The same of the platform capability needs: a platform module id of the image, not a service. */
  platformNeeds: [number, number, boolean][];
  /** [owner hash, pool name hash, count]. */
  claims: [number, number, number][];
  /** [service hash, local kind, keys]. */
  groups: [number, number, number[]][];
  /** [service name hash, version]. */
  provides: [number, number][];
  resources: {
    name: number;
    limit: number;
    limitSrc: number;
    aggregate: number;
    scaleSrc: number;
    limitKind: number;
    scale: number;
    drawsOwner: number;
    drawsName: number;
  }[];
  /** [pool name hash, 4 characters]. */
  labels: [number, string][];
  /** The first 8 bytes of the stock firmware's SHA-256 as 16 hex digits (the FW item of a port file); null when there is none. */
  fw: string | null;
}

export interface DecodedHeader {
  name: string;
  /** The role word of the header: 0 module, 1 service, 2 port file. */
  role: number;
  /** The runtime version the file was built for (header word 0x30, bit 31 the trace flag), the module's version and the file size field. */
  runtime: number;
  version: number;
  size: number;
  /** The ABI fingerprint of a service file (header word 0x3c); 0 for a module and for a service in C. */
  abi: number;
  /** Null (unknown) when the header table cannot be read. */
  group: Group | null;
  /** Null when the file has no header table this runtime reads (an older or a newer packer, or a damaged table): `tableError` says which. */
  table: HeaderTable | null;
  tableError: string | null;
}

/** Whether a file of `length` bytes is the whole file: its header names the file's size. A cut file is not. */
export const isWholeFile = (header: Pick<DecodedHeader, 'size'>, length: number): boolean => header.size === length;

/** What the workbench asks of the header decoder: null for bytes that are not a file of the format. The bytes may be a prefix that holds the header and its table. */
export interface HeaderReader {
  header(bytes: Uint8Array): DecodedHeader | null;
}

/** The role words of the header (`DecodedHeader.role`). */
export const ROLE_MODULE = 0;
export const ROLE_SERVICE = 1;
export const ROLE_PORT = 2;
