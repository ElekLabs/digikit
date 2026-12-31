// A fake Mantra device for the store tests: the service, a test clock and the record of calls.
import type { QueryError } from '@digi/module-ui';
import type { Clock } from '../../workbench/clock';
import type { loadInterpreter } from '../../workbench/script-editor/interpreter';
import type {
  GetGeneratorReply,
  GetParamReply,
  GetScriptReply,
  GetStateReply,
  GetTracksReply,
  GetTrigsReply,
  LoadScriptsReply,
  Param,
  SetTrackReply,
  Track,
} from '../../workbench/gen/mantra_pb.js';
import type { MantraService } from '../../workbench/mantra-store';

export const generators = [
  {
    name: 'alpha',
    script: 101,
    label: 'Alpha',
    description: 'The first.',
    params: [
      { name: 'amount', label: 'Amount', kind: 0, min: 0, max: 100, defaultValue: 4, choices: [] },
      { name: 'shape', label: 'Shape', kind: 1, min: 0, max: 2, defaultValue: 0, choices: ['Flat', 'Round', 'Sharp'] },
    ],
  },
  {
    name: 'beta',
    script: 102,
    label: 'Beta',
    description: 'The second.',
    params: [{ name: 'skew', label: 'Skew', kind: 0, min: 0, max: 50, defaultValue: 1, choices: [] }],
  },
  {
    name: 'gamma',
    script: 103,
    label: 'Gamma',
    description: 'The third.',
    // kind 2: the value ends at the track's length; its declared max is the longest track
    params: [{ name: 'hits', label: 'Hits', kind: 2, min: 0, max: 128, defaultValue: 4, choices: [] }],
  },
];

/** A reply or message as the store reads it: the fields it uses, without the protobuf wrapper. */
const msg = <T>(fields: object) => fields as unknown as T;

/** A 16-byte mask with the bits of `steps` (counted from 1) set. */
export function maskOf(...steps: number[]): Uint8Array {
  const mask = new Uint8Array(16);
  for (const step of steps) mask[(step - 1) >> 3]! |= 1 << ((step - 1) & 7);
  return mask;
}

export function track(n: number, over: Partial<Track> = {}): Track {
  return msg<Track>({ track: n, on: false, generator: 'alpha', gone: false, values: [4, 0], revision: 1, ...over });
}

/** The bytes of one GetScript reply, and of each fake script, so that it needs two replies. */
const PIECE = 768;
const SCRIPT_BYTES = 1000;

type ScriptVm = Awaited<ReturnType<typeof loadInterpreter>>;
/** A run of the fake interpreter, with the script it loaded. */
export type FakeRun = Parameters<ScriptVm['run']>[0] & { script: number };

/**
 * An interpreter that records its runs. An even pass plays the even steps (counted from 1), an odd pass the odd ones.
 * A pass from `failFrom` fails.
 */
export function fakeInterpreter() {
  const fake = {
    loads: 0,
    runs: [] as FakeRun[],
    failFrom: Infinity,
    load: async (): Promise<ScriptVm> => {
      fake.loads++;
      let script = 0;
      return {
        load: (bytes) => ((script = bytes[0]!), bytes.length === SCRIPT_BYTES ? null : 'bad-file'),
        run: (run) => {
          fake.runs.push({ ...run, script });
          if (run.pass >= fake.failFrom) return { error: 'divide-by-zero' };
          return { steps: Array.from({ length: run.length }, (_, s) => (s % 2 === (run.pass % 2 ? 0 : 1) ? 'x' : '.')).join('') };
        },
      };
    },
  };
  return fake;
}

type Outcome<T> = { ok: true; value: T } | { ok: false; error: QueryError };

export class FakeClock implements Clock {
  #now = 0;
  #timers: { at: number; run: () => void; id: number }[] = [];
  #ids = 0;
  now() {
    return this.#now;
  }
  after(ms: number, run: () => void) {
    const id = ++this.#ids;
    this.#timers.push({ at: this.#now + ms, run, id });
    return () => {
      this.#timers = this.#timers.filter((t) => t.id !== id);
    };
  }
  get waiting() {
    return this.#timers.length;
  }
  /** Runs the timer that is due first. */
  next() {
    const due = this.#timers.toSorted((a, b) => a.at - b.at || a.id - b.id)[0];
    this.#timers = this.#timers.filter((t) => t !== due);
    this.#now = Math.max(this.#now, due?.at ?? 0);
    due?.run();
  }
  /** Moves time on and runs no timer: a tab that the browser does not wake. */
  sleep(ms: number) {
    this.#now += ms;
  }
  /** Moves time on, runs the timers that are ready, and lets promises settle. */
  async advance(ms: number) {
    const end = this.#now + ms;
    for (;;) {
      await settle();
      const due = this.#timers.filter((t) => t.at <= end).toSorted((a, b) => a.at - b.at || a.id - b.id)[0];
      if (!due) break;
      this.#timers = this.#timers.filter((t) => t !== due);
      this.#now = due.at;
      due.run();
    }
    this.#now = end;
    await settle();
  }
}

export const settle = async () => {
  for (let i = 0; i < 30; i++) await Promise.resolve();
};

export class FakeDevice {
  tracks: Track[];
  /** The device's scripts, in list order. */
  generators = generators;
  scriptsRevision = 1;
  /** The revision of all settings. Each track has its own (`Track.revision`). */
  revision = 1;
  /** The stored values of each "track:generator". */
  stored = new Map<string, number[]>();
  /** The length of each track; 0 for unknown. */
  length = 16;
  /** `content` of the script that made the picked steps. */
  stateScript = 0;
  pass = 3;
  heard = true;
  blocked = 0;
  /** The trigs of each track. A track without an entry has a trig on every step; an empty array is unknown. */
  trigs = new Map<number, Uint8Array>();
  /** The picked steps of each active track in the state. */
  stateMask = new Uint8Array(16).fill(0x55);
  /** A pending answer: `busy` the next n calls of a method, or a failure for the next call. */
  busy = new Map<string, number>();
  fail = new Map<string, QueryError>();
  /** Holds the next call of a method until the test lets it go. */
  gates = new Map<string, Promise<void>>();
  calls: string[] = [];
  requests: { method: string; request: Record<string, unknown> }[] = [];
  maxActive = 0;
  #active = 0;

  constructor(tracks: Track[]) {
    this.tracks = tracks;
  }

  /** Another writer changes a track: both revisions move. */
  changeOnDevice(n: number, over: Partial<Track>) {
    this.#put(n, over);
  }

  #put(n: number, over: Partial<Track>) {
    this.tracks = this.tracks.map((t) => (t.track === n ? track(n, { ...t, ...over, revision: t.revision + 1 }) : t));
    this.revision++;
  }

  hold(method: string): () => void {
    let open!: () => void;
    this.gates.set(method, new Promise<void>((resolve) => (open = resolve)));
    return open;
  }

  count(method: string) {
    return this.calls.filter((c) => c === method).length;
  }

  async #call<T>(method: string, request: Record<string, unknown>, answer: () => T): Promise<Outcome<T>> {
    this.#active++;
    this.maxActive = Math.max(this.maxActive, this.#active);
    this.calls.push(method);
    this.requests.push({ method, request });
    try {
      const gate = this.gates.get(method);
      if (gate) {
        this.gates.delete(method);
        await gate;
      }
      await Promise.resolve();
      const left = this.busy.get(method) ?? 0;
      if (left > 0) {
        this.busy.set(method, left - 1);
        return { ok: false, error: { kind: 'busy' } };
      }
      const failure = this.fail.get(method);
      if (failure) {
        this.fail.delete(method);
        return { ok: false, error: failure };
      }
      return { ok: true, value: answer() };
    } finally {
      this.#active--;
    }
  }

  service: MantraService = {
    getGenerator: ({ index }) =>
      this.#call('getGenerator', { index }, () => {
        const g = this.generators[index ?? 0];
        return msg<GetGeneratorReply>({
          found: !!g,
          total: this.generators.length,
          generator: g ? { name: g.name, label: g.label, description: g.description, script: g.script, paramCount: g.params.length } : undefined,
        });
      }),
    getScript: ({ index, offset }) =>
      this.#call('getScript', { index, offset }, () => {
        const g = this.generators[index ?? 0];
        if (!g) return msg<GetScriptReply>({ found: false, data: new Uint8Array(0) });
        const bytes = new Uint8Array(SCRIPT_BYTES).fill(g.script);
        return msg<GetScriptReply>({ found: true, script: g.script, size: bytes.length, data: bytes.slice(offset, (offset ?? 0) + PIECE) });
      }),
    loadScripts: () => this.#call('loadScripts', {}, () => msg<LoadScriptsReply>({})),
    getParam: ({ generator, param }) =>
      this.#call('getParam', { generator, param }, () => {
        const p = this.generators[generator ?? 0]?.params[param ?? 0];
        return msg<GetParamReply>({ found: !!p, param: p ? msg<Param>(p) : undefined });
      }),
    getTracks: ({ firstTrack }) =>
      this.#call('getTracks', { firstTrack }, () => {
        const first = firstTrack ?? 0;
        const next = first + 8;
        return msg<GetTracksReply>({
          revision: this.revision,
          total: this.tracks.length,
          tracks: this.tracks.slice(first, next),
          next: next < this.tracks.length ? next : 0,
        });
      }),
    setTrack: (request) =>
      this.#call('setTrack', { ...request }, () => {
        const t = this.tracks.find((x) => x.track === request.track)!;
        const answer = (changed = false) =>
          msg<SetTrackReply>({
            changed,
            revision: this.revision,
            track: this.tracks.find((x) => x.track === request.track),
            script: this.generators.find((x) => x.name === request.generator)?.script ?? 0,
          });
        if (request.generator === '') {
          // no generator named: only the switch
          if (t.on !== request.on && request.revision !== t.revision) return answer(true);
          if (t.on !== request.on) this.#put(t.track, { on: request.on });
          return answer();
        }
        const g = this.generators.find((x) => x.name === request.generator)!;
        if (request.values?.length && request.script !== g.script) return answer(true);
        const values = g.params.map(
          (p, i) => request.values?.[i] ?? (t.generator === g.name ? t.values[i] : undefined) ?? this.stored.get(`${t.track}:${g.name}`)?.[i] ?? p.defaultValue,
        );
        const same = t.on === request.on && t.generator === g.name && values.every((v, i) => v === t.values[i]);
        if (!same && request.revision !== t.revision) return answer(true);
        if (!same) {
          this.stored.set(`${t.track}:${g.name}`, values);
          this.#put(t.track, { on: request.on, generator: g.name, values });
        }
        return answer();
      }),
    getState: () =>
      this.#call('getState', {}, () =>
        msg<GetStateReply>({
          revision: this.revision,
          blocked: this.blocked,
          scriptsRevision: this.scriptsRevision,
          driven: this.tracks
            .filter((t) => t.on && !t.gone && !((this.blocked >>> t.track) & 1))
            .map((t) => ({ track: t.track, heard: this.heard, pass: this.pass, mask: this.stateMask, script: this.stateScript })),
        }),
      ),
    getTrigs: () =>
      this.#call('getTrigs', {}, () =>
        msg<GetTrigsReply>({ tracks: this.tracks.map((t) => ({ steps: this.trigs.get(t.track) ?? new Uint8Array(16).fill(0xff), length: this.length })) }),
      ),
  };
}
