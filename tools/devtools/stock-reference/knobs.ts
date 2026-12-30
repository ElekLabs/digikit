// The stock knobs that are measured: where each is on the panel, what must be set for it to be heard, and its control change
// (the public manuals' CC tables; the recorder checks each one against the value it moves and drops it when nothing moves).

/** One press on the way to a page. */
export interface Press {
  key: string;
  held?: string;
}

export interface Knob {
  name: string;
  /** Presses from the main screen of a fresh session. */
  page: Press[];
  encoder: 'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G' | 'H';
  cc?: number;
  /** Control changes sent before the takes, `[number, value]`: what makes the knob audible. */
  before?: [number, number][];
  /** A knob to turn to its end before the takes, on the knob's page. */
  lower?: Knob['encoder'];
  /** The knob changes the pitch: the measures count that like a fault. */
  pitch?: boolean;
  /** Read when a note starts, or silent at its start, where the voice ends: the note is struck every 0.25 s. */
  struck?: boolean;
  /** The firmware applies the value only to a new note, so a movement is not heard in the note that sounds. */
  nextNote?: boolean;
  /** Why moving the knob makes new sound by design: its rows do not count towards a limit. */
  addsSound?: string;
}

interface Sends {
  delay: number;
  reverb: number;
  chorus: number;
}

const FLTR = [{ key: 'FLTR' }];
const AMP = [{ key: 'AMP' }];
const FX = [{ key: 'FX' }];
const sendPage = (n: number): Press[] => Array.from({ length: n }, () => ({ key: 'FX', held: 'FUNC' }));

/** The track, send and master knobs that both devices have, with the device's own control changes. */
function shared(cc: Partial<Record<string, number>>, sends: Sends): Knob[] {
  const knob = (name: string, page: Press[], encoder: Knob['encoder'], more: Partial<Knob> = {}): Knob => ({
    name,
    page,
    encoder,
    cc: cc[name],
    ...more,
  });
  return [
    knob('filter frequency', FLTR, 'E', { struck: true }),
    knob('filter resonance', FLTR, 'F', { before: [[cc['filter frequency']!, 64]] }),
    knob('amp volume', AMP, 'H', { struck: true }),
    knob('amp pan', AMP, 'G'),
    knob('overdrive', FX, 'B'),
    knob('bit reduction', FX, 'A', {
      addsSound: 'the knob crushes the wave: the effect itself reads as a fault',
    }),
    knob('delay send', FX, 'E'),
    knob('reverb send', FX, 'F'),
    knob('chorus send', FX, 'G'),
    knob('delay feedback', sendPage(1), 'D', {
      before: [[sends.delay, 100]],
      addsSound: 'the echoes build up to full level: there is no steady sound at rest',
    }),
    knob('reverb decay', sendPage(2), 'B', { before: [[sends.reverb, 100]] }),
    knob('chorus depth', sendPage(3), 'A', { before: [[sends.chorus, 100]] }),
    knob('compressor dry/wet', [{ key: 'MOD', held: 'FUNC' }], 'H', { lower: 'A' }),
  ];
}

/** A device that plays samples: the sample machine's knobs. The main screen is its first source page. */
export const SAMPLE_KNOBS: Knob[] = [
  { name: 'sample tune', page: [], encoder: 'A', cc: 16, pitch: true },
  { name: 'sample start', page: [], encoder: 'E', cc: 20, struck: true, nextNote: true },
  ...shared(
    {
      'filter frequency': 74,
      'filter resonance': 75,
      'amp volume': 89,
      'amp pan': 90,
      overdrive: 57,
      'bit reduction': 54,
      'delay send': 84,
      'reverb send': 85,
      'chorus send': 12,
    },
    { delay: 84, reverb: 85, chorus: 12 },
  ),
];

/** A device that synthesises: the FM machine's knobs. The main screen is its first source page. */
export const SYNTH_KNOBS: Knob[] = [
  { name: 'ratio C', page: [], encoder: 'B', pitch: true },
  { name: 'feedback', page: [], encoder: 'G' },
  { name: 'operator A level', page: [{ key: 'SRC' }], encoder: 'D' },
  ...shared(
    {
      'filter frequency': 16,
      'filter resonance': 17,
      'amp volume': 90,
      'amp pan': 89,
      overdrive: 81,
      'bit reduction': 78,
      'delay send': 30,
      'reverb send': 31,
      'chorus send': 29,
    },
    { delay: 30, reverb: 31, chorus: 29 },
  ),
];
