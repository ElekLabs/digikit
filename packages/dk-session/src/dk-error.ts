// A failed request as an error: the daemon's or the device's refusal with its status name.
import { LOAD_STATUS, STATUS as GSTATUS } from './gen_proto.ts';

export class DkError extends Error {
  kind: string;
  /** The spec's status name (`E_FULL`) for a device error. */
  status?: string;
  freeBytes?: number;
  /** The revision a module settings refusal carried. */
  revision?: number;
  constructor(j: { error: string; kind: string; status?: string; free_bytes?: number | null }) {
    super(j.error);
    this.kind = j.kind;
    this.status = j.status;
    this.freeBytes = j.free_bytes ?? undefined;
  }
}

const STATUS_NAMES = new Map<number, [string, string]>([
  ...LOAD_STATUS.map(([c, n, t]) => [c, [n, t]] as [number, [string, string]]),
  ...GSTATUS.map(([c, n, t]) => [c, [n, t]] as [number, [string, string]]),
]);

/** `E_NOFILE` for -59 (a protocol status wins over a load status with the same number: E_READ is both). */
export function statusName(code: number): string {
  return STATUS_NAMES.get(code)?.[0] ?? `status ${code}`;
}

/** A device status as an error: `what: E_NOFILE (that path is not in the store)`. */
export function deviceError(what: string, status: number, body?: Uint8Array): DkError {
  const [name, text] = STATUS_NAMES.get(status) ?? [`status ${status}`, ''];
  let free: number | undefined;
  if (name === 'E_FULL' && body && body.length >= 4) free = new DataView(body.buffer, body.byteOffset, 4).getUint32(0);
  return new DkError({
    error: `${what}: ${name}${text ? ` (${text})` : ''}`,
    kind: 'device',
    status: name,
    free_bytes: free,
  });
}
