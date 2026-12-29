// A made-up firmware index for tests and the preview: invented names and addresses, no firmware data.
import type {
  FirmwareBlock,
  FirmwareCodeMap,
  FirmwareCpu,
  FirmwareDatabase,
  FirmwareExploreHost,
  FirmwareFunction,
  FirmwareFunctionRef,
  FirmwareHow,
  FirmwareParameter,
  FirmwarePath,
  FirmwareRow,
  FirmwareSectionId,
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
  mark: nameSource === null ? null : ['declared', 'finding', 'symbol'].includes(nameSource) ? 'sure' : 'guess',
  carriedFrom: null,
  ...more,
});

const block = ref(0x100100, 'Demo block', 'declared');
const cutoff = ref(0x100200, 'Demo cutoff', 'finding');
const knob = ref(0x100300, 'Demo knob value', 'observed', { carriedFrom: { device: 'dn2', firmware: '1.12' } });
const filter = ref(0x100400, 'Demo filter', 'declared');
const smoothing = ref(0x100500, 'Demo smoothing', 'finding');
const envelope = ref(0x100600, null, null, { label: 'envelope' });
const frame = ref(0x900100, 'Demo sender', 'declared');
const filterPage = ref(0x900200, 'Demo page', 'symbol');
const functions = [block, cutoff, knob, filter, smoothing, envelope, frame, filterPage];

/** As many functions again of each processor as a list needs before it scrolls: every third has a name. */
const filler = (count: number) =>
  [0x200000, 0xa00000].flatMap((base) =>
    Array.from({ length: count }, (_, i) =>
      i % 3 ? ref(base + i * 16, null, null) : ref(base + i * 16, `Demo step ${i / 3 + 1}`, 'symbol'),
    ),
  );
const sourceOrder = ['declared', 'finding', 'observed', 'carried', 'symbol'];
/** As the index orders them: the named ones by source and name, then the rest by address. */
const inOrder = (items: FirmwareFunctionRef[]) => {
  const rank = (item: FirmwareFunctionRef) => (item.name ? sourceOrder.indexOf(item.nameSource!) : sourceOrder.length);
  return items.toSorted((a, b) => rank(a) - rank(b) || (a.name ?? '').localeCompare(b.name ?? '') || a.entry - b.entry);
};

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
    cost: sharc ? { insns: 64, note: null } : null,
    path: chosen ? pathOf(chosen, of) : null,
    reads: sharc ? reads : null,
    readsNote: null,
    responds: sharc ? responds : null,
    respondsNote: null,
    callers: { functions: of === cutoff ? [{ ...block, sites: 1 }] : [], more: 0 },
    callersOutside: 0,
    callees: { functions: of === cutoff ? [{ ...knob, sites: 2 }] : [], more: 0 },
    outside: of === cutoff ? [{ address: 0x100f00, jump: false }] : [],
    unknownCalls: of === cutoff ? 3 : 0,
    unknownJumps: 0,
    callsNote: sharc ? null : 'Some calls through a register are not in this list.',
    pair: of === cutoff ? { device: 'dn2', sha256: FAKE_RELEASES[1]!.sha256, entry: cutoff.entry } : null,
    pairNote: null,
    evidence:
      of === cutoff
        ? [
            { kind: 'observed', text: 'Derives state from Demo Amount.', ref: 'a made-up run' },
            { kind: 'ai_note', text: 'demo mixer: adds two made-up buffers', ref: 'written by AI, made up' },
          ]
        : [],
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
  /** Made-up functions of each processor beyond the few that have a page of their own. */
  filler?: number;
}

/** A made-up map: the functions with a page of their own, then the filler in runs by address. */
function codeMap(all: FirmwareFunctionRef[], cpu: FirmwareCpu): FirmwareCodeMap {
  const own = all.filter((item) => item.cpu === cpu).toSorted((a, b) => a.entry - b.entry);
  const index = (of: FirmwareFunctionRef) => own.indexOf(of);
  const described = own.flatMap((item, i) => (functions.includes(item) ? [i] : []));
  const rest = own.flatMap((item, i) => (functions.includes(item) ? [] : [i]));
  const blocks: FirmwareBlock[] = [
    { name: cpu === 'sharc' ? `Demo cutoff +${described.length - 1}` : 'DemoPage', functions: described },
  ];
  // uneven, as real blocks are
  for (let at = 0, size = 90; at < rest.length; at += size, size = 24 + ((size * 7) % 61)) {
    const run = rest.slice(at, at + size);
    const [first, last] = [run[0]!, run.at(-1)!].map((i) => own[i]!.entry.toString(16));
    blocks.push({ name: `${first}–${last}`, functions: run });
  }
  const calls: [number, number][] =
    cpu === 'sharc'
      ? [
          [index(block), index(cutoff)],
          [index(cutoff), index(knob)],
          [index(filter), index(cutoff)],
          [index(knob), index(smoothing)],
        ]
      : [[index(frame), index(filterPage)]];
  return {
    cpu,
    // a made-up size that grows and shrinks, so that tiles differ
    functions: own.map((item, i) => ({
      entry: item.entry,
      size: functions.includes(item) ? 900 - described.indexOf(i) * 90 : 16 + ((i * 37) % 29) ** 2,
      name: item.name,
      label: item.label,
      mark: item.mark,
    })),
    blocks: blocks.filter((made) => made.functions.length),
    calls,
    measured: parameters.filter(({ id }) => observed.some(([of, parameter]) => of.cpu === cpu && parameter.id === id)),
  };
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
  const all = [...functions, ...filler(options.filler ?? 0)];
  return {
    releases: async () => FAKE_RELEASES,
    databases: async (sha256) => databases(sha256),
    async list(sha256, query) {
      const words = query.text.toLowerCase().split(/\s+/).filter(Boolean);
      const matches = (text: string) => words.every((word) => text.toLowerCase().includes(word));
      const asked = (cpu: 'sharc' | 'coldfire') =>
        (!query.cpu || query.cpu === cpu) && !(options.noMain && cpu === 'coldfire');
      const found = (cpu: 'sharc' | 'coldfire'): FirmwareRow[] =>
        inOrder(all.filter((item) => asked(cpu) && item.cpu === cpu))
          .filter((item) => !query.namedOnly || item.name)
          // every made-up function of its own page has to do with the cutoff
          .filter((item) => {
            const about = functions.includes(item) ? ' demo cutoff' : '';
            return matches(`${item.name ?? item.label ?? ''} 0x${item.entry.toString(16)}${about}`);
          })
          .map((item) => ({ ...item, kind: 'function', string: null }));
      const narrowed = parameters.filter((item) =>
        matches(`${item.page} ${item.name} ${item === amount ? 'cutoff' : ''}`),
      );
      const sections: [FirmwareSectionId, FirmwareRow[]][] = [
        [
          'parameters',
          asked('sharc') || asked('coldfire') ? narrowed.map((item) => ({ ...item, kind: 'parameter' })) : [],
        ],
        ['dsp', found('sharc')],
        ['main', found('coldfire')],
      ];
      return {
        revision: 'made-up',
        sections: sections.map(([id, rows]) => ({ id, count: rows.length })),
        offset: query.offset,
        rows: sections.flatMap(([, rows]) => rows).slice(query.offset, query.offset + query.limit),
        via: words.length && narrowed.length === 1 ? narrowed[0]!.id : null,
        databases: databases(sha256),
      };
    },
    async function(_sha256, cpu, entry, via) {
      const found = all.find((item) => item.cpu === cpu && item.entry === entry);
      return found ? page(found, via) : null;
    },
    async parameter(_sha256, id) {
      return parameterPage(id);
    },
    async codeMap(_sha256, cpu) {
      return codeMap(all, cpu);
    },
    async matches(sha256, text) {
      const found: Record<FirmwareCpu, number[]> = { sharc: [], coldfire: [] };
      if (!text.trim()) return found;
      const listed = await this.list(sha256, { text, namedOnly: false, offset: 0, limit: Number.MAX_SAFE_INTEGER });
      for (const row of listed.rows) if (row.kind === 'function') found[row.cpu].push(row.entry);
      return found;
    },
    async locate(_sha256, addresses) {
      return addresses.map(({ cpu, address }) => {
        if (options.noMain && cpu === 'coldfire') return { state: 'no-database' };
        // a made-up function is 128 addresses long, or as long as the gap between the filler entries
        const holder = all.find(
          (item) =>
            item.cpu === cpu && item.entry <= address && address < item.entry + (functions.includes(item) ? 128 : 16),
        );
        return holder ? { state: 'found', ...holder, offset: address - holder.entry } : { state: 'unknown' };
      });
    },
  };
}
