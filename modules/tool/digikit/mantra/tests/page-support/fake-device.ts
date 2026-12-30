// A fake Mantra device for the store tests: the service the store calls (answers built from a small state the test changes), a clock the test moves by hand, and the
// facts the tests ask about: which calls came, in what order, and whether two were ever in flight at once.
import type { QueryError } from '@digi/module-ui';
import type { Clock } from '../../workbench/clock';
import type { GetGeneratorReply, GetParamReply, GetStateReply, GetTracksReply, Param, PreviewReply, SetTrackReply, Track } from '../../workbench/gen/mantra_pb.js';
import type { MantraService } from '../../workbench/mantra-store';

export const generators = [
  {
    name: 'alpha',
    label: 'Alpha',
    description: 'The first.',
    params: [
      { name: 'amount', label: 'Amount', kind: 0, min: 0, max: 100, defaultValue: 4, choices: [] },
      { name: 'shape', label: 'Shape', kind: 1, min: 0, max: 2, defaultValue: 0, choices: ['Flat', 'Round', 'Sharp'] },
    ],
  },
  {
    name: 'beta',
    label: 'Beta',
    description: 'The second.',
    params: [{ name: 'skew', label: 'Skew', kind: 0, min: 0, max: 50, defaultValue: 1, choices: [] }],
  },
  {
    name: 'gamma',
    label: 'Gamma',
    description: 'The third.',
    // a number whose largest value is the length of the track (kind 2), the declared max being the longest track
    params: [{ name: 'hits', label: 'Hits', kind: 2, min: 0, max: 128, defaultValue: 4, choices: [] }],
  },
];

/** A reply or message as the store reads it: the fields it uses, without the protobuf wrapper. */
const msg = <T>(fields: object) => fields as unknown as T;

export function track(n: number, over: Partial<Track> = {}): Track {
  return msg<Track>({ track: n, on: false, generator: 'alpha', gone: false, values: [4, 0], revision: 1, ...over });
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
  /** Moves time on, running what falls due in order, and lets the promises that follow each run settle. */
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
  /** The revision of all the settings; each track has its own (`Track.revision`), which moves only when that track changes. */
  revision = 1;
  /** What the device stored for a generator of a track ("track:generator"), which comes back when the generator is chosen again. */
  stored = new Map<string, number[]>();
  /** The length the state gives each driven track: 0 for none now. */
  stateLength = 16;
  pass = 3;
  heard = true;
  blocked = 0;
  /** A pending answer: `busy` the next n calls of a method, or a failure for the next call. */
  busy = new Map<string, number>();
  fail = new Map<string, QueryError>();
  /** Holds the next call of a method until the test lets it go. */
  gates = new Map<string, Promise<void>>();
  calls: string[] = [];
  requests: { method: string; request: Record<string, unknown> }[] = [];
  maxActive = 0;
  #active = 0;
  previewAvailable = true;
  previewLength = 16;

  constructor(tracks: Track[]) {
    this.tracks = tracks;
  }

  /** Another writer changes a track: its revision and the revision of all the settings move. */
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
        const g = generators[index ?? 0];
        return msg<GetGeneratorReply>({
          found: !!g,
          total: generators.length,
          generator: g ? { name: g.name, label: g.label, description: g.description, paramCount: g.params.length } : undefined,
        });
      }),
    getParam: ({ generator, param }) =>
      this.#call('getParam', { generator, param }, () => {
        const p = generators[generator ?? 0]?.params[param ?? 0];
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
          msg<SetTrackReply>({ changed, revision: this.revision, track: this.tracks.find((x) => x.track === request.track) });
        if (request.generator === '') {
          // no generator named: only the switch, whatever the track holds
          if (t.on !== request.on && request.revision !== t.revision) return answer(true);
          if (t.on !== request.on) this.#put(t.track, { on: request.on });
          return answer();
        }
        const g = generators.find((x) => x.name === request.generator)!;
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
          driven: this.tracks
            .filter((t) => t.on && !t.gone && !((this.blocked >>> t.track) & 1))
            .map((t) => ({ track: t.track, heard: this.heard, pass: this.pass, mask: new Uint8Array(16).fill(0x55), length: this.stateLength })),
        }),
      ),
    preview: ({ track: n, passes }) =>
      this.#call('preview', { track: n, passes }, () =>
        msg<PreviewReply>({
          // as the device: a track that is off or has no generator has no passes, but its length is known
          available: this.previewAvailable && !!this.tracks.find((t) => t.track === n && t.on && !t.gone),
          firstPass: this.pass,
          length: this.previewLength,
          masks: Array.from({ length: passes ?? 0 }, (_, i) => ({ steps: new Uint8Array(16).fill(i % 2 ? 0xaa : 0x55) })),
        }),
      ),
  };
}
