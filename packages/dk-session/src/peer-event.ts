// The PEER_STAGE and PEER_EVENT events of the runtime's log (docs/INSTRUMENTATION.md "Peer events"): the boot steps of the peer CPU and the records of its receiver's ring.
import type { FieldValue } from './runtime-log.ts';

/** The steps of a peer boot (`PeerBootStep` in runtime/platform/peer-audio/src/wire.h). */
export const PEER_STEPS: Readonly<Record<number, string>> = {
  1: 'entered',
  2: 'copied',
  3: 'cleared',
  4: 'jumping',
  5: 'first_render',
  6: 'ready',
};
export const PEER_STEP_ENTERED = 1;

/** The codes of a PEER_EVENT (`PeerEventCode` of wire.h and the codes of the MAIN drain). */
export const PEER_EVENT_CODES: Readonly<Record<number, string>> = {
  1: 'guard',
  0x80: 'bad_window',
  0x81: 'lost',
};

const hex8 = (n: number) => (n >>> 0).toString(16).padStart(8, '0');

/** The fields of a PEER_STAGE event: `detail` is a hex word (an address, a stack pointer or a version; 0 for a read-back that found no difference). */
export function peerStageFields(a: readonly number[]): Record<string, FieldValue> {
  const step = a[1] ?? 0;
  return { generation: a[0] ?? 0, step: PEER_STEPS[step] ?? String(step), detail: hex8(a[2] ?? 0) };
}

/** The fields of a PEER_EVENT: its code by name and the three arguments. */
export function peerEventFields(a: readonly number[]): Record<string, FieldValue> {
  const code = a[1] ?? 0;
  return {
    generation: a[0] ?? 0,
    code: PEER_EVENT_CODES[code] ?? String(code),
    a: a[2] ?? 0,
    b: a[3] ?? 0,
    c: a[4] ?? 0,
  };
}
