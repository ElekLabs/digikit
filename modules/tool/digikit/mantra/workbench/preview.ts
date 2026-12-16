// The preview's answers to the Mantra queries, with no device: sixteen fake tracks that show every state the page has (on with each generator, off, taken by another
// module, a generator this build no longer has) and tracks of several lengths. A pass advances every few state requests. The masks are made here, not by the device's
// generators (the page shows what the device says), but they behave like the real ones: gravity plays as many steps as its density, always the same, and spiral plays
// that many too and moves one of them each pass. The generators' declarations are the module's own (`gen/generators.ts`).
import { memoryQueryService, type MemoryQueryService } from '@digi/module-ui';
import { generators } from './gen/generators';
import { Mantra } from './gen/mantra_pb.js';

export const schema = { module: 'digikit/mantra', name: 'Mantra', version: 1, settings: [] } as const;

const TRACKS_PER_PAGE = 8;
/** State requests per pass: the page asks about four times a second, so this is a pass every two seconds. */
const POLLS_PER_PASS = 8;
/** Steps of a bar: the places gravity weighs. */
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
  /** Another module owns the track. */
  blocked?: boolean;
  /** The values each generator holds for the track, by generator name. */
  saved: Record<string, number[]>;
  /** Moves whenever the track's stored value does (the revision of this track). */
  revision: number;
}

const declared = (name: string | undefined) => generators.find((g) => g.name === name);
const defaults = (name: string | undefined) => declared(name)?.params.map((p) => p.default) ?? [];

const fakeTrack = (generator: string | undefined, length: number, on: boolean, density?: number, blocked = false): FakeTrack => ({
  on,
  generator,
  length,
  blocked,
  revision: 1,
  saved: generator && density !== undefined ? { [generator]: defaults(generator).map((d, i) => (i === 0 ? density : d)) } : {},
});

const first = generators[0]?.name;
const second = generators[1]?.name ?? first;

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
    fakeTrack(first, 16, true, 3),
    fakeTrack(second, 64, false),
    fakeTrack(second, 16, true, 7),
    fakeTrack(first, 8, true, 2),
    fakeTrack(first, 24, true, 9),
    fakeTrack(second, 16, false),
    fakeTrack(first, 48, true, 12),
    fakeTrack(second, 20, true, 6),
  ];
}

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** The places of a bar from the heaviest: the downbeat, the other quarters, the offbeats of the eighths, then the sixteenths. */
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

/** Spiral: a window of `density` golden-ratio points that slides one point each pass, so a pass is the last with one hit moved. */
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

/** The mask of `pass` for a track's settings: every step when its generator is gone, and the steps past the track's length play as programmed. */
function fakeMask(pass: number, t: FakeTrack): Uint8Array {
  const mask = new Uint8Array(16);
  const values = t.generator ? (t.saved[t.generator] ?? defaults(t.generator)) : [];
  const density = clamp(values[0] ?? t.length, 0, t.length);
  const steps =
    t.generator === undefined
      ? Array.from({ length: MAX_STEPS }, (_, step) => step)
      : t.generator === 'spiral'
        ? spiralSteps(density, values[1] ?? 0, pass, t.length)
        : gravitySteps(density, t.length);
  for (const step of steps) mask[step >> 3]! |= 1 << (step & 7);
  for (let step = t.length; step < MAX_STEPS; step++) mask[step >> 3]! |= 1 << (step & 7);
  return mask;
}

export default function previewQueries(): MemoryQueryService {
  const tracks = makeTracks();
  let revision = 1;
  let polls = 0;
  const pass = () => 20 + Math.floor(polls / POLLS_PER_PASS);
  const driven = (index: number) => {
    const t = tracks[index]!;
    return t.on && t.generator !== undefined && !t.blocked;
  };
  const trackMessage = (index: number) => {
    const t = tracks[index]!;
    const g = declared(t.generator);
    return {
      track: index,
      on: t.on,
      generator: t.generator ?? '',
      gone: t.generator === undefined,
      values: g ? g.params.map((p, i) => t.saved[g.name]?.[i] ?? p.default) : [],
      revision: t.revision,
    };
  };

  return memoryQueryService(Mantra, {
    getGenerator: ({ index }) => {
      const g = generators[index];
      if (!g) return { found: false, total: generators.length };
      return { found: true, total: generators.length, generator: { name: g.name, label: g.label, description: g.description, paramCount: g.params.length } };
    },
    getParam: ({ generator, param }) => {
      const p = generators[generator]?.params[param];
      if (!p) return { found: false };
      return {
        found: true,
        param: {
          name: p.name,
          label: p.label,
          kind: p.kind === 'choice' ? 1 : 'maxIsLength' in p ? 2 : 0,
          min: p.kind === 'choice' ? 0 : p.min,
          max: p.kind === 'choice' ? p.choices.length - 1 : p.max,
          defaultValue: p.default,
          choices: p.kind === 'choice' ? [...p.choices] : [],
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
        const given = request.values[i] ?? t.saved[g.name]?.[i] ?? p.default;
        return p.kind === 'choice' ? clamp(given, 0, p.choices.length - 1) : clamp(given, p.min, p.max);
      });
      const same = t.on === request.on && t.generator === g.name && values.every((v, i) => v === (t.saved[g.name]?.[i] ?? g.params[i]!.default));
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
        driven: tracks.flatMap((t, index) => (driven(index) ? [{ track: index, heard: true, pass: pass(), mask: fakeMask(pass(), t), length: t.length }] : [])),
        blocked: tracks.reduce((bits, t, index) => (t.on && t.blocked ? bits | (1 << index) : bits), 0),
      };
    },
    preview: ({ track, passes }) => {
      const t = tracks[track];
      if (!t) return { available: false, length: 0 };
      if (!t.on || t.generator === undefined) return { available: false, length: t.length };
      const now = pass();
      return {
        available: true,
        firstPass: now,
        length: t.length,
        masks: Array.from({ length: passes }, (_, i) => ({ steps: fakeMask(now + i, t) })),
      };
    },
  });
}
