// A made-up firmware index for tests and the preview: invented names and addresses, no firmware data.
import type {
  FirmwareDatabase,
  FirmwareExploreHost,
  FirmwareFunction,
  FirmwareFunctionRef,
  FirmwareHit,
  FirmwareHow,
  FirmwareParameter,
  FirmwarePath,
} from './firmware-index.ts';

export const FAKE_RELEASES = [
  { device: 'dt2', firmware: '1.17', sha256: 'a'.repeat(64) },
  { device: 'dn2', firmware: '1.12', sha256: 'b'.repeat(64) },
];

const ref = (
  entry: number,
  name: string | null,
  nameSource: string | null,
  more: Partial<FirmwareFunctionRef> = {},
): FirmwareFunctionRef => ({
  cpu: entry >= 0x900000 ? 'coldfire' : 'sharc',
  entry,
  name,
  label: null,
  nameSource,
  mark: nameSource === null ? null : ['declared', 'finding', 'note'].includes(nameSource) ? 'sure' : 'guess',
  carriedFrom: null,
  ...more,
});

const block = ref(0x100100, 'Demo block', 'declared');
const cutoff = ref(0x100200, 'Demo cutoff', 'finding');
const knob = ref(0x100300, 'Demo knob value', 'observed', { carriedFrom: { device: 'dn2', firmware: '1.12' } });
const filter = ref(0x100400, 'Demo filter', 'declared');
const smoothing = ref(0x100500, 'Demo smoothing', 'note');
const envelope = ref(0x100600, null, null, { label: 'envelope' });
const frame = ref(0x900100, 'Demo sender', 'declared');
const filterPage = ref(0x900200, 'Demo page', 'symbol');
const functions = [block, cutoff, knob, filter, smoothing, envelope, frame, filterPage];

const demo = (name: string) => ({ id: `Demo/${name}@1`, page: 'Demo', name, scope: 'track' });
const amount = demo('Amount');
const parameters = [amount, ...['Depth', 'Rate', 'Shape', 'Tone', 'Level', 'Mix'].map(demo)];

/** What the made-up runs saw: function, parameter, how, when. */
const observed: [FirmwareFunctionRef, typeof amount, FirmwareHow, number | null][] = [
  [cutoff, amount, 'derives', 1.5],
  [knob, amount, 'derives', 2.4],
  [filter, amount, 'derives', 5],
  [smoothing, amount, 'signal', 8],
  ...parameters.slice(1).map((other): (typeof observed)[number] => [cutoff, other, 'signal', null]),
];

const responders = (id: string, how: FirmwareHow) =>
  observed
    .filter(([, parameter, as]) => parameter.id === id && as === how)
    .map(([of, , , firstMs]) => ({ ...of, firstMs }));

function pathOf(id: string, focus?: FirmwareFunctionRef): FirmwarePath | null {
  if (id !== amount.id) return null;
  const steps = [
    { ...cutoff, role: 'reads' as const, firstMs: null },
    { ...knob, role: 'derives' as const, firstMs: 2.4 },
    { ...filter, role: 'derives' as const, firstMs: 5 },
    ...(focus === smoothing ? [{ ...smoothing, role: 'signal' as const, firstMs: 8 }] : []),
  ];
  return { parameter: amount, steps, more: 0, sound: true, tests: 1 };
}

function page(of: FirmwareFunctionRef, via?: string): FirmwareFunction {
  const sharc = of.cpu === 'sharc';
  const reads = of === cutoff ? [{ ...amount, how: 'direct load of its frame word' }] : [];
  const responds = observed
    .filter(([item]) => item === of)
    .map(([, parameter, how, firstMs]) => ({ ...parameter, how, firstMs }));
  const related = [...new Set([...reads, ...responds].map((parameter) => parameter.id))];
  const chosen = related.find((id) => id === via) ?? (related.length === 1 ? related[0] : undefined);
  return {
    ...of,
    role: null,
    text: null,
    insns: 64,
    cost: sharc ? 64 : null,
    costNote: sharc ? null : 'no static estimate for ColdFire code',
    path: chosen ? pathOf(chosen, of) : null,
    reads,
    readsNote: sharc ? null : 'The analysis of the main processor does not record loads.',
    responds,
    respondsNote: null,
    callers: { functions: of === cutoff ? [{ ...block, sites: 1 }] : [], more: 0 },
    callersOutside: 0,
    callees: { functions: of === cutoff ? [{ ...knob, sites: 2 }] : [], more: 0 },
    outside: of === cutoff ? [{ address: 0x100f00, jump: false }] : [],
    unknownCalls: of === cutoff ? 3 : 0,
    unknownJumps: 0,
    callsNote: null,
    pair: of === cutoff ? { device: 'dn2', sha256: FAKE_RELEASES[1]!.sha256, entry: cutoff.entry } : null,
    pairNote: null,
    evidence:
      of === cutoff ? [{ kind: 'observed', text: 'Derives state from Demo Amount.', ref: 'a made-up run' }] : [],
  };
}

function parameterPage(id: string): FirmwareParameter | null {
  const found = parameters.find((item) => item.id === id);
  if (!found) return null;
  return {
    ...found,
    short: found === amount ? 'AMT' : null,
    alias: found === amount ? 'cutoff' : null,
    readers: found === amount ? [cutoff] : [],
    readersNote: null,
    derives: responders(id, 'derives'),
    signal: responders(id, 'signal'),
    respondsNote: null,
    path: pathOf(id),
  };
}

export interface FakeExploreOptions {
  /** The main processor's database is not there. */
  noMain?: boolean;
}

export function createFakeExplore(options: FakeExploreOptions = {}): FirmwareExploreHost {
  const databases = (sha256: string): FirmwareDatabase[] => {
    const release = FAKE_RELEASES.find((item) => item.sha256 === sha256) ?? FAKE_RELEASES[0]!;
    const dir = `out/firmware/${release.device}-${release.firmware}`;
    const ready = { state: 'ready', message: null, command: null, buildDate: '2026-12-28T11:00:00Z' } as const;
    const missing = {
      state: 'missing',
      message: 'No database at this path.',
      command: `uv run python -m tools.coldfire.fw build --device ${release.device} --firmware ${release.firmware} --core main`,
      buildDate: null,
    } as const;
    return [
      { cpu: 'sharc', path: `${dir}/dsp/firmware.sqlite`, ...ready },
      { cpu: 'coldfire', path: `${dir}/main/firmware.sqlite`, ...(options.noMain ? missing : ready) },
    ];
  };
  return {
    releases: async () => FAKE_RELEASES,
    databases: async (sha256) => databases(sha256),
    async search(sha256, query) {
      const words = query.text.toLowerCase().split(/\s+/).filter(Boolean);
      const matches = (text: string) => words.length > 0 && words.every((word) => text.toLowerCase().includes(word));
      const hits = (cpu: 'sharc' | 'coldfire') => {
        const asked = (!query.cpu || query.cpu === cpu) && !(options.noMain && cpu === 'coldfire');
        const found: FirmwareHit[] = functions
          .filter((item) => asked && item.cpu === cpu)
          .filter((item) => !query.namedOnly || item.name)
          // every made-up function has to do with the cutoff
          .filter((item) => matches(`${item.name ?? item.label} 0x${item.entry.toString(16)} demo cutoff`))
          .map((item) => ({ ...item, string: null }));
        return { hits: found.slice(0, query.limit), more: found.length > query.limit };
      };
      return {
        parameters: matches('Demo Amount cutoff') ? [amount] : [],
        dsp: hits('sharc'),
        main: hits('coldfire'),
        databases: databases(sha256),
      };
    },
    async function(_sha256, cpu, entry, via) {
      const found = functions.find((item) => item.cpu === cpu && item.entry === entry);
      return found ? page(found, via) : null;
    },
    async parameter(_sha256, id) {
      return parameterPage(id);
    },
  };
}
