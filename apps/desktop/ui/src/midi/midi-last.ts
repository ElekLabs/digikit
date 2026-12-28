// The last message the emulated device was sent, as text for the panel. An NRPN is four control changes, so the reader keeps the parameter
// each channel selected (CC 99 and 98) and names a data entry (CC 6, 38) as that NRPN. Host tests: tests/midi/midi-last.test.ts.

export interface LastMessage {
  kind: string;
  /** The controller, NRPN or note number; '' for a message without one. */
  number: string;
  value?: number;
  channel?: number;
}

const NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
/** Note 60 is C4. */
export const noteName = (key: number): string => `${NAMES[key % 12]}${Math.floor(key / 12) - 1}`;

export function createLastReader() {
  const selected = new Map<number, { msb?: number; lsb?: number; data: number }>();

  return {
    /** What `bytes` (one whole message) says. */
    read(bytes: Uint8Array): LastMessage {
      const [status = 0, one = 0, two = 0] = bytes;
      if (status >= 0xf0) {
        const names: Record<number, string> = { 0xfa: 'Start', 0xfb: 'Continue', 0xfc: 'Stop' };
        return { kind: names[status] ?? 'System', number: '' };
      }
      const channel = (status & 0x0f) + 1;
      const note = `${one} (${noteName(one)})`;
      switch (status & 0xf0) {
        case 0x80:
          return { kind: 'Note Off', number: note, value: two, channel };
        case 0x90:
          return { kind: two ? 'Note On' : 'Note Off', number: note, value: two, channel };
        case 0xa0:
          return { kind: 'Key Pressure', number: note, value: two, channel };
        case 0xc0:
          return { kind: 'Program Change', number: String(one), channel };
        case 0xd0:
          return { kind: 'Pressure', number: '', value: one, channel };
        case 0xe0:
          return { kind: 'Pitch Bend', number: '', value: (two << 7) | one, channel };
      }
      const nrpn = selected.get(channel) ?? { data: 0 };
      selected.set(channel, nrpn);
      if (one === 99) nrpn.msb = two;
      else if (one === 98) nrpn.lsb = two;
      // another parameter selection (RPN) ends the NRPN
      else if (one === 101 || one === 100) selected.delete(channel);
      else if ((one === 6 || one === 38) && nrpn.msb !== undefined && nrpn.lsb !== undefined) {
        nrpn.data = one === 6 ? two << 7 : (nrpn.data & ~0x7f) | two;
        return { kind: 'NRPN', number: `${nrpn.msb}:${nrpn.lsb}`, value: nrpn.data, channel };
      }
      return { kind: 'CC', number: String(one), value: two, channel };
    },
  };
}
