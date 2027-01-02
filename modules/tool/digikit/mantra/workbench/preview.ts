// Fake answers to the Mantra queries, for a preview with no device.
// 16 tracks show each page state, with several lengths. A pass advances every few state requests.
// The steps that play now only look like the device's: gravity and spiral pick `density` steps,
// and wander shows gravity's. The declarations and the compiled scripts are those of the module,
// so the page makes the coming passes as for a device.
// Saved scripts are the files of the simulated card, read on `LoadScripts` as on a device.
import { memoryQueryService, type MemoryQueryService, type ModuleFileClient } from '@digi/module-ui';
import { Mantra } from './gen/mantra_pb.js';
import { capitalFirst } from './script-editor/capital-first';
import { savedScripts } from './script-editor/saved-declarations';
import { shippedDeclarations } from './script-editor/shipped-scripts';

export const schema = { module: 'digikit/mantra', name: 'Mantra', version: 1, settings: [] } as const;

const TRACKS_PER_PAGE = 8;
/** State requests per pass: the page asks about 4 times a second. */
const POLLS_PER_PASS = 8;
/** The steps of a bar. */
const BAR = 16;
/** The longest a track can be. */
const MAX_STEPS = 128;
/** 2^32 / phi: the golden ratio as a fraction of a 32-bit turn. */
const PHI32 = 0x9e3779b9;

interface FakeTrack {
  on: boolean;
  /** The chosen generator's name; undefined when the stored one is not in this build. */
  generator: string | undefined;
  length: number;
  /** False for a track with no trigs. */
  hasTrigs: boolean;
  /** Another module has the track. */
  taken?: boolean;
  /** The values each generator holds for the track, by generator name. */
  saved: Record<string, number[]>;
  /** The revision of the track. */
  revision: number;
}

/** The bytes of one GetScript reply. */
const PIECE = 768;

// any number that differs between the scripts
const shipped = shippedDeclarations().map((g, index) => ({ ...g, scriptHash: index + 1 }));

type Generator = (typeof shipped)[number];

const defaultsOf = (name: string | undefined) => shipped.find((g) => g.name === name)?.params.map((p) => p.def) ?? [];

/** The places of a bar with a trig: some that gravity picks, some that rest, and some with none. */
const BAR_TRIGS = [0, 3, 4, 7, 8, 10, 12, 14, 15];

const fakeTrack = (generator: string | undefined, length: number, on: boolean, density?: number, taken = false, hasTrigs = true): FakeTrack => ({
  on,
  generator,
  length,
  hasTrigs,
  taken,
  revision: 1,
  saved: generator && density !== undefined ? { [generator]: defaultsOf(generator).map((d, i) => (i === 0 ? density : d)) } : {},
});

const [first, second = first, third = second] = shipped.map((g) => g.name);

/** Sixteen tracks: every state, and lengths from 8 to 128 steps. */
function makeTracks(): FakeTrack[] {
  return [
    fakeTrack(first, 16, true, 6),
    fakeTrack(second, 12, true),
    fakeTrack(first, 16, false),
    fakeTrack(second, 32, true, 8),
    fakeTrack(first, 16, false),
    fakeTrack(first, 128, true, 24),
    fakeTrack(second, 16, true, 5, true),
    fakeTrack(undefined, 16, true),
    fakeTrack(first, 16, true, 3, false, false),
    fakeTrack(second, 64, false),
    fakeTrack(third, 16, true, 7),
    fakeTrack(first, 8, true, 2),
    fakeTrack(first, 24, true, 9),
    fakeTrack(second, 16, false),
    fakeTrack(first, 48, true, 12),
    fakeTrack(second, 20, true, 6),
  ];
}

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** The places of a bar from the heaviest: downbeat, quarters, eighth offbeats, sixteenths. */
const BAR_ORDER = [0, 8, 4, 12, 2, 6, 10, 14, 1, 3, 5, 7, 9, 11, 13, 15];

/** Gravity: the heaviest places of each bar first, the same every pass. */
function gravitySteps(density: number, length: number): number[] {
  const steps: number[] = [];
  for (const place of BAR_ORDER) {
    for (let bar = 0; bar * BAR < length; bar++) {
      const step = bar * BAR + place;
      if (step < length) steps.push(step);
    }
  }
  return steps.slice(0, density);
}

/** Spiral: `density` golden-ratio points that move one point each pass. */
function spiralSteps(density: number, offset: number, pass: number, length: number): number[] {
  const taken = new Set<number>();
  for (let i = 0; i < density; i++) {
    const turn = Math.imul(pass + i, PHI32) >>> 0;
    let step = ((((turn >>> 16) * length) >>> 16) + (offset % length)) % length;
    while (taken.has(step)) step = (step + 1) % length;
    taken.add(step);
  }
  return [...taken];
}

/** The steps of `pass`: all when the generator is missing, and all past the track's length. */
function fakeMask(pass: number, t: FakeTrack, found: Generator | undefined): Uint8Array {
  const mask = new Uint8Array(16);
  const values = found ? (t.saved[found.name] ?? found.params.map((p) => p.def)) : [];
  const density = clamp(values[0] ?? t.length, 0, t.length);
  const steps =
    found === undefined
      ? Array.from({ length: MAX_STEPS }, (_, step) => step)
      : t.generator === 'spiral'
        ? spiralSteps(density, values[1] ?? 0, pass, t.length)
        : gravitySteps(density, t.length);
  for (const step of steps) mask[step >> 3]! |= 1 << (step & 7);
  for (let step = t.length; step < MAX_STEPS; step++) mask[step >> 3]! |= 1 << (step & 7);
  return mask;
}

/** The trigs of the track, all below its length. */
function fakeTrigs(t: FakeTrack): Uint8Array {
  const trigs = new Uint8Array(16);
  if (!t.hasTrigs) return trigs;
  for (let step = 0; step < t.length; step++) if (BAR_TRIGS.includes(step % BAR)) trigs[step >> 3]! |= 1 << (step & 7);
  return trigs;
}

export default function previewQueries(_loaded?: unknown, files?: ModuleFileClient): MemoryQueryService {
  const tracks = makeTracks();
  let generators = shipped;
  let scriptsRevision = 0;
  let listed = '';
  const declared = (name: string | undefined) => generators.find((g) => g.name === name);
  const loadScripts = async () => {
    generators = [...shipped, ...(files ? await savedScripts(files) : [])];
    const now = generators.map((g) => `${g.name} ${g.scriptHash}`).join();
    if (now !== listed) scriptsRevision++;
    listed = now;
  };
  // a card that is not ready yet has no saved script
  void loadScripts().catch(() => {});
  let revision = 1;
  let polls = 0;
  const pass = () => 20 + Math.floor(polls / POLLS_PER_PASS);
  const driven = (index: number) => {
    const t = tracks[index]!;
    return t.on && declared(t.generator) !== undefined && !t.taken;
  };
  const trackMessage = (index: number) => {
    const t = tracks[index]!;
    const g = declared(t.generator);
    return {
      track: index,
      on: t.on,
      generator: g?.name ?? '',
      gone: !g,
      values: g ? g.params.map((p, i) => t.saved[g.name]?.[i] ?? p.def) : [],
      revision: t.revision,
    };
  };

  return memoryQueryService(Mantra, {
    getGenerator: ({ index }) => {
      const g = generators[index];
      if (!g) return { found: false, total: generators.length };
      const { name, label, description, scriptHash } = g;
      return { found: true, total: generators.length, generator: { name, label, description, scriptHash, paramCount: g.params.length } };
    },
    getScript: ({ index, offset }) => {
      const g = generators[index];
      if (!g) return { found: false };
      return { found: true, scriptHash: g.scriptHash, size: g.bytes.length, data: g.bytes.slice(offset, offset + PIECE) };
    },
    getParam: ({ generator, param }) => {
      const p = generators[generator]?.params[param];
      if (!p) return { found: false };
      return {
        found: true,
        param: {
          name: p.name,
          label: capitalFirst(p.name),
          kind: p.choices ? 1 : p.max === 'length' ? 2 : 0,
          min: p.min,
          max: p.max === 'length' ? MAX_STEPS : p.max,
          defaultValue: p.def,
          choices: [...(p.choices ?? [])],
        },
      };
    },
    getTracks: ({ firstTrack }) => {
      const page = tracks.slice(firstTrack, firstTrack + TRACKS_PER_PAGE).map((_, i) => trackMessage(firstTrack + i));
      const next = firstTrack + TRACKS_PER_PAGE;
      return { revision, total: tracks.length, tracks: page, next: next < tracks.length ? next : 0 };
    },
    setTrack: (request) => {
      const t = tracks[request.track];
      if (!t) throw new Error('unknown track');
      if (request.generator === '') {
        // no generator named: only the switch
        if (t.on !== request.on) {
          if (request.revision !== t.revision) return { changed: true, revision, track: trackMessage(request.track) };
          t.on = request.on;
          t.revision++;
          revision++;
        }
        return { changed: false, revision, track: trackMessage(request.track) };
      }
      const g = declared(request.generator);
      if (!g) throw new Error('unknown generator');
      const values = g.params.map((p, i) => {
        const given = request.values.find((v) => v.name === p.name)?.value ?? t.saved[g.name]?.[i] ?? p.def;
        return clamp(given, p.min, p.max === 'length' ? MAX_STEPS : p.max);
      });
      const same = t.on === request.on && t.generator === g.name && values.every((v, i) => v === (t.saved[g.name]?.[i] ?? g.params[i]!.def));
      if (!same && request.revision !== t.revision) return { changed: true, revision, track: trackMessage(request.track) };
      if (!same) {
        t.on = request.on;
        t.generator = g.name;
        t.saved[g.name] = values;
        t.revision++;
        revision++;
      }
      return { changed: false, revision, track: trackMessage(request.track) };
    },
    getState: () => {
      polls++;
      return {
        revision,
        driven: tracks.flatMap((t, index) =>
          driven(index) ? [{ track: index, stepsKnown: true, pass: pass(), mask: fakeMask(pass(), t, declared(t.generator)), scriptHash: declared(t.generator)!.scriptHash }] : [],
        ),
        taken: tracks.reduce((bits, t, index) => (t.on && t.taken ? bits | (1 << index) : bits), 0),
        scriptsRevision,
        // the fake card is read before LoadScripts answers
        scriptsReading: 2,
      };
    },
    getTrigs: () => ({ tracks: tracks.map((t) => ({ steps: fakeTrigs(t), length: t.length })) }),
    loadScripts: async () => {
      await loadScripts();
      return {};
    },
    preview: () => ({}),
  });
}
