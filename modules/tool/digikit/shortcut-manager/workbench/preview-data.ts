// Sample instruments for the preview and the tests: the keys of each one, the stock uses of a few combinations and the shortcuts of
// four modules. The numbers are the DK_KEY_* values of <dk/shared/keys.h>; the data is made up and is not what a device reports.

export interface SampleKey {
  code: number;
  name: string;
  hold: boolean;
  press: boolean;
  first: number;
  count: number;
}

export interface Keys {
  hold: number;
  /** The first key of the press, and how many keys from it. */
  first: number;
  count: number;
}

export interface SampleAction {
  moduleName: string;
  label: string;
  /** The keys of the module. */
  keys: Keys;
  pageOnly?: boolean;
  /** The instrument has none of the key groups the action takes. */
  noGroup?: boolean;
}

export interface SampleInstrument {
  keys: SampleKey[];
  stock: (Keys & { name: string })[];
  actions: SampleAction[];
}

const NAMES = [
  'PAGE_TRIG SRC FLTR AMP FX MOD PRESET SETTINGS TEMPO YES UP NO LEFT DOWN RIGHT TRK FUNC KEYBOARD RECORD PLAY STOP PAGE PTN SONG',
  Array.from({ length: 16 }, (_, i) => `TRIG${i + 1}`).join(' '),
]
  .join(' ')
  .split(' ');

/** The names the device gives where they are not those above (key_text of the module). */
const LABELS: Record<string, string> = {
  PAGE_TRIG: 'TRIG',
  ...Object.fromEntries(Array.from({ length: 16 }, (_, i) => [`TRIG${i + 1}`, `TRIG ${i + 1}`])),
};

/** The DK_KEY_* number of a key name. */
export const key = (name: string): number => NAMES.indexOf(name) + 1;

const TRIGS: SampleKey = {
  code: 0x102,
  name: 'TRIG 1-16',
  hold: false,
  press: true,
  first: key('TRIG1'),
  count: 16,
};

const one = (keys: string): Keys => {
  const [hold, press] = keys.split('+') as [string, string];
  return { hold: key(hold), first: key(press), count: 1 };
};
const trigs = (hold: string): Keys => ({ hold: key(hold), first: TRIGS.first, count: TRIGS.count });

/** The keys of an instrument without those `absent`; `printed`: what its panel prints where that is not the key's name. */
function keysOf(absent: string[], printed: Record<string, string> = {}): SampleKey[] {
  const holds = ['FUNC', 'TRK', 'PTN'];
  const singles = NAMES.filter((name) => !absent.includes(name)).map((name) => ({
    code: key(name),
    name: printed[name] ?? LABELS[name] ?? name,
    hold: holds.includes(name),
    press: !holds.includes(name),
    first: key(name),
    count: 1,
  }));
  return [...singles, TRIGS];
}

const actions: SampleAction[] = [
  { moduleName: 'Mantra', label: 'Mantra page', keys: one('FUNC+PLAY') },
  { moduleName: 'Mantra', label: 'Freeze the pass', keys: one('FUNC+YES'), pageOnly: true },
  { moduleName: 'Track Manager', label: 'Track manager', keys: one('TRK+PAGE') },
  { moduleName: 'Track Manager', label: 'Track name hint', keys: one('TRK+YES') },
  { moduleName: 'Track Solo', label: 'Solo a track', keys: trigs('TRK') },
  { moduleName: 'Clasher', label: 'Randomize steps', keys: one('TRK+YES') },
];

const stock: SampleInstrument['stock'] = [
  { ...one('FUNC+PLAY'), name: 'CLEAR PATTERN' },
  { ...one('FUNC+STOP'), name: 'PASTE PATTERN' },
  { ...one('FUNC+RECORD'), name: 'COPY PATTERN' },
  { ...trigs('FUNC'), name: 'MUTE TRACKS' },
];

export const instruments = {
  dt2: { keys: keysOf([]), stock, actions },
  dn2: { keys: keysOf([], { SRC: 'SYN' }), stock, actions },
  st: {
    keys: keysOf(['PRESET', 'KEYBOARD', 'SONG'], { SRC: 'SYN', MOD: 'LFO' }),
    stock,
    actions: actions.filter((action) => action.moduleName !== 'Track Solo'),
  },
} satisfies Record<string, SampleInstrument>;
