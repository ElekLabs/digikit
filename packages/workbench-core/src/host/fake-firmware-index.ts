// A made-up firmware index for tests and the preview: invented names and addresses, no firmware data.
import type {
  FirmwareDatabase,
  FirmwareExploreHost,
  FirmwareFunction,
  FirmwareFunctionRef,
  FirmwareHit,
  FirmwareParameter,
} from './firmware-index.ts';

export const FAKE_RELEASES = [
  { device: 'dt2', firmware: '1.17', sha256: 'a'.repeat(64) },
  { device: 'dn2', firmware: '1.12', sha256: 'b'.repeat(64) },
];

const ref = (entry: number, name: string | null, nameSource: string | null): FirmwareFunctionRef => ({
  cpu: entry >= 0x900000 ? 'coldfire' : 'sharc',
  entry,
  name,
  nameSource,
});

const block = ref(0x100100, 'Demo block', 'declared');
const cutoff = ref(0x100200, 'Demo cutoff', 'finding');
const knob = ref(0x100300, 'Demo knob value', 'note');
const filter = ref(0x100400, 'Demo filter', 'declared');
const smoothing = ref(0x100500, '~Demo smoothing', 'note');
const envelope = ref(0x100600, 'envelope', 'rule');
const frame = ref(0x900100, 'Demo sender', 'declared');
const filterPage = ref(0x900200, 'Demo page', 'symbol');
const functions = [block, cutoff, knob, filter, smoothing, envelope, frame, filterPage];

const frequency = { id: 'Demo/Amount@1', page: 'Demo', name: 'Amount', scope: 'track' };

function page(of: FirmwareFunctionRef): FirmwareFunction {
  const sharc = of.cpu === 'sharc';
  const reads = of === cutoff ? [{ ...frequency, how: 'direct load of its frame word' }] : [];
  return {
    ...of,
    nameMark: null,
    role: null,
    text: null,
    insns: 64,
    cost: sharc ? 64 : null,
    costNote: sharc ? null : 'no static estimate for ColdFire code',
    path: of === cutoff ? { parameter: frequency, others: 0, functions: [cutoff] } : null,
    reads,
    readsNote: sharc ? null : 'no ColdFire analysis records who reads a parameter',
    callers: { functions: of === cutoff ? [{ ...block, sites: 1 }] : [], more: 0 },
    callersOutside: 0,
    callees: { functions: of === cutoff ? [{ ...knob, sites: 2 }] : [], more: 0 },
    outside: of === cutoff ? [{ address: 0x100f00, jump: false }] : [],
    unknownCalls: of === cutoff ? 3 : 0,
    unknownJumps: 0,
    callsNote: null,
    pair: of === cutoff ? { release: 'dn2-1.12', entry: cutoff.entry } : null,
    pairNote: null,
    evidence: of === cutoff ? [{ kind: 'note', text: 'Changed first when the knob was turned.', ref: 'a trial' }] : [],
  };
}

const parameter: FirmwareParameter = {
  ...frequency,
  short: 'AMT',
  alias: 'cutoff',
  readers: [cutoff],
  readersNote: null,
};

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
          .filter((item) => !query.namedOnly || (item.name && item.nameSource !== 'rule'))
          // every made-up function has to do with the cutoff
          .filter((item) => matches(`${item.name ?? ''} 0x${item.entry.toString(16)} demo cutoff`))
          .map((item) => ({ ...item, string: null }));
        return { hits: found.slice(0, query.limit), more: found.length > query.limit };
      };
      return {
        parameters: matches('Demo Amount cutoff') ? [frequency] : [],
        dsp: hits('sharc'),
        main: hits('coldfire'),
        databases: databases(sha256),
      };
    },
    async function(_sha256, cpu, entry) {
      const found = functions.find((item) => item.cpu === cpu && item.entry === entry);
      return found ? page(found) : null;
    },
    async parameter(_sha256, id) {
      return id === parameter.id ? parameter : null;
    },
  };
}
