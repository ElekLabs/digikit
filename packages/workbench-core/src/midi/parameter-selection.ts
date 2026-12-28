// Which NRPN (or RPN) each channel has selected. A data entry (CC 6, 38, 96, 97) writes what was selected last, and two senders share one
// receiver: a knob's NRPN between an outside controller's selection (CC 99 and 98, or 101 and 100) and its data entry would take that
// data. So before an outside data entry the outside selection is sent again when something else was selected since. Tested through the
// stream: tests/midi-stream.test.ts.

interface Selected {
  rpn: boolean;
  msb?: number;
  lsb?: number;
}

/** The CC numbers that select: [RPN, the high byte]. */
const SELECTS: Record<number, readonly [rpn: boolean, high: boolean]> = {
  99: [false, true],
  98: [false, false],
  101: [true, true],
  100: [true, false],
};
const DATA = new Set([6, 38, 96, 97]);

const same = (a: Selected, b: Selected | undefined) => a.rpn === b?.rpn && a.msb === b.msb && a.lsb === b.lsb;

function select(before: Selected | undefined, number: number, value: number): Selected {
  const [rpn, high] = SELECTS[number]!;
  const base = before?.rpn === rpn ? before : { rpn };
  return high ? { ...base, msb: value } : { ...base, lsb: value };
}

export function createParameterSelection() {
  /** What the outside sender selected, and what the receiver has selected. */
  const outside = new Map<number, Selected>();
  const receiver = new Map<number, Selected>();

  return {
    /** The messages to send for `message`: itself, after the outside selection where the receiver lost it. */
    pass(message: number[], fromOutside: boolean): number[][] {
      const [status = 0, number = 0, value = 0] = message;
      if ((status & 0xf0) !== 0xb0) return [message];
      const channel = status & 0x0f;
      if (SELECTS[number]) {
        receiver.set(channel, select(receiver.get(channel), number, value));
        if (fromOutside) outside.set(channel, select(outside.get(channel), number, value));
        return [message];
      }
      const wanted = outside.get(channel);
      if (!fromOutside || !DATA.has(number) || !wanted || same(wanted, receiver.get(channel))) return [message];
      receiver.set(channel, wanted);
      const [high, low] = wanted.rpn ? ([101, 100] as const) : ([99, 98] as const);
      return [
        ...(wanted.msb === undefined ? [] : [[status, high, wanted.msb]]),
        ...(wanted.lsb === undefined ? [] : [[status, low, wanted.lsb]]),
        message,
      ];
    },
    /** A send failed: what the receiver has selected is not known. */
    forgetSent() {
      receiver.clear();
    },
  };
}
