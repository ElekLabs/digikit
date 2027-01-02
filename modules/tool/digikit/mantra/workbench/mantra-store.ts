import { batch, type Accessor } from 'solid-js';
import type { LiveHandle, LiveQueries, QueryError, QueryOutcome } from '@digi/module-ui';
import { cell } from './cell';
import type { Clock } from './clock';
import { queryErrorText } from './device-text';
import type { MantraService } from './mantra-service';
import { ComingPasses, type Coming } from './coming-passes';
import { readDeclared, readScript, readScriptNamed, type Declared } from './declared';
import { type Driven, type GetStateReply, type GetTrigsReply, type Track } from './gen/mantra_pb.js';
import { PRIORITY, RequestQueue } from './request-queue';
import type { ScriptVm } from './script-editor/interpreter';
import type { DeviceScripts, ReadingEnd } from './script-editor/script-library';
import { TrackEdits, type Field, type Notice, type Shown } from './track-edits';
import { MAX_LENGTH } from './steps';

export type { Field, Notice };
export type { MantraService };

/** How often the page asks for the state: the steps change with the passes. */
export const POLL_MS = 250;
/** A device that does not answer for this long ends a wait for its card. */
export const SILENT_MS = 10_000;
/** `GetStateReply.scripts_reading` (mantra.proto). */
const READING = { untold: 0, runs: 1, failed: 3 } as const;
/** The next passes the page shows. */
export const PASSES_SHOWN = 8;

/** One track as the page shows it: device values, with the user's edit on top until written. */
export interface TrackView extends Shown {
  track: number;
  /** On, but another module has the track. */
  taken: boolean;
  /** The picked steps, while mantra controls the track. */
  mask: Uint8Array | undefined;
  /** The trigs that are not muted. undefined when unknown. */
  trigs: Uint8Array | undefined;
  /** The track's length; 0 when unknown. */
  length: number;
}

export type Status = 'loading' | 'ready' | 'failed';

interface Generators {
  scriptsRevision: number;
  generators: Declared[];
  tracks: Tracks;
}

/** Every track, and the revision of all the settings they were read at. */
interface Tracks {
  revision: number;
  tracks: Track[];
}

/**
 * The Mantra page's state. It reads the device and keeps the data up to date.
 * It reads the state, the generators, the tracks and the trigs, and the script of the selected track.
 * It reads the tracks again when the state has a new revision, and the generators too when the
 * scripts have one. `ComingPasses` makes the passes after the one that plays.
 * `TrackEdits` holds the user's edits, which the store shows over the read values.
 * `open` starts it and `close` ends it.
 */
export class MantraStore implements DeviceScripts {
  readonly #service: MantraService;
  readonly #queue: RequestQueue;
  readonly #edits: TrackEdits;

  readonly #status = cell<Status>('loading');
  readonly #failure = cell<QueryError | undefined>(undefined);
  readonly #lost = cell(false);
  readonly #generators = cell<readonly Declared[]>([]);
  readonly #device = cell<readonly Track[]>([]);
  readonly #state = cell<GetStateReply | undefined>(undefined);
  /** `missing`: the mantra on the device has no GetTrigs. */
  readonly #trigs = cell<GetTrigsReply | 'missing' | undefined>(undefined);
  readonly #selected = cell(0);
  /** The mantra on the device has no GetScript. */
  readonly #noScripts = cell(false);
  readonly #coming: ComingPasses;

  /** The revision the shown tracks were read at. */
  #tracksRevision = 0;
  /** `scripts_revision` of the state when the generators were read. */
  #scriptsRevision = 0;

  readonly #live: LiveQueries;
  readonly #clock: Clock;
  /** Who waits for the end of the card reading. */
  readonly #waiting = new Set<(end: ReadingEnd) => void>();
  #stopLimit: (() => void) | undefined;

  #closed = false;
  #reads: { device: LiveHandle; state: LiveHandle; trigs: LiveHandle; script: LiveHandle } | undefined;

  constructor(deps: { service: MantraService; clock: Clock; live: LiveQueries; interpreter: () => Promise<ScriptVm>; retryMs?: number }) {
    this.#coming = new ComingPasses(deps.interpreter, PASSES_SHOWN);
    this.#service = deps.service;
    this.#live = deps.live;
    this.#clock = deps.clock;
    this.#queue = new RequestQueue(deps.clock, { retryMs: deps.retryMs });
    this.#edits = new TrackEdits({
      service: deps.service,
      queue: this.#queue,
      host: {
        device: (track) => this.#device.get().find((t) => t.track === track),
        declared: (name) => this.generator(name),
        wrote: (track) => {
          if (track) this.#putDevice(track);
          // an older read must not replace this answer
          this.#reads?.device.refresh();
        },
        reread: async () => {
          const out = await this.#readTracks();
          if (out.ok && !this.#isClosed()) this.#putTracks(out.value);
          this.#reads?.device.refresh();
        },
      },
    });
  }

  // What the page reads.

  status: Accessor<Status> = () => this.#status.get();
  /** Why the page could not load, in a sentence. */
  failure: Accessor<string> = () => {
    const error = this.#failure.get();
    return error ? queryErrorText(error) : '';
  };
  /** The page could not load because no device answers. */
  unreachable: Accessor<boolean> = () => ['unavailable', 'timeout'].includes(this.#failure.get()?.kind ?? '');
  /** The device stopped answering the poll. */
  lost: Accessor<boolean> = () => this.#lost.get();
  generators: Accessor<readonly Declared[]> = () => this.#generators.get();
  selected: Accessor<number> = () => this.#selected.get();

  /** Every track, in order. */
  tracks(): TrackView[] {
    return this.#device.get().map((track) => this.#view(track));
  }

  /** The selected track, or none before the device has answered. */
  track(): TrackView | undefined {
    return this.tracks().find((view) => view.track === this.selected());
  }

  /** `scripts_revision` of the last state. */
  scriptsRevision: Accessor<number | undefined> = () => this.#state.get()?.scriptsRevision;

  reload() {
    return this.#queue.submit(PRIORITY.edit, undefined, () => this.#service.loadScripts({}));
  }

  tellsReading(): boolean | undefined {
    const state = this.#state.get();
    return state && state.scriptsReading !== READING.untold;
  }

  readingEnd(): Promise<ReadingEnd> {
    return new Promise((resolve) => {
      if (!this.#reads) return resolve('silent');
      this.#waiting.add(resolve);
      // drops an answer that is on its way, so no state from before this call counts
      this.#reads.state.refresh();
    });
  }

  script(name: string): Promise<QueryOutcome<Uint8Array | undefined>> {
    return readScriptNamed(this.#service, (run) => this.#queue.submit(PRIORITY.script, undefined, run), name);
  }

  generator(name: string): Declared | undefined {
    return this.generators().find((g) => g.name === name);
  }

  /** The length of `track` in steps as the device last said, the longest a track can be before it has. */
  length(track: number): number {
    const length = this.#trackTrigs(track)?.length ?? 0; // 0: unknown now
    return length === 0 ? MAX_LENGTH : length;
  }

  /** The pass that plays and the coming ones of the selected track. None when mantra does not play it or an input is not there. */
  passes(): (Coming & { length: number; trigs: Uint8Array }) | undefined {
    const view = this.track();
    if (!view?.on || view.gone || view.taken || !view.valuesKnown) return undefined;
    const scriptHash = this.generator(view.generator)?.scriptHash;
    const driven = this.#driven(view.track);
    const { trigs, length } = view;
    if (scriptHash === undefined || !driven || !trigs || !length) return undefined;
    const now = { pass: driven.pass, mask: driven.mask, scriptHash: driven.scriptHash };
    const coming = this.#coming.of({ scriptHash, track: view.track, length, values: view.values, trigs, now });
    return coming && { ...coming, length, trigs };
  }

  /** Why the steps of the selected track cannot show. */
  trigsNote(): string | undefined {
    if (this.#trigs.get() === 'missing' || this.#noScripts.get()) return 'Update Mantra on the device to see the steps.';
    return this.#trigsOf(this.selected()) ? undefined : 'The trigs are not known yet.';
  }

  /** The note for a control of `track`: what failed, or what the device changed. */
  notice(track: number): Notice | undefined {
    return this.#edits.notice(track);
  }

  // What the user does.

  /** Starts reading. Safe to call again after a failure: it reads again. */
  async open() {
    if (this.#isClosed()) return;
    this.#stopReads();
    this.#status.set('loading');
    this.#failure.set(undefined);
    const failure = await this.#load();
    if (this.#isClosed()) return;
    if (failure) {
      this.#failure.set(failure);
      this.#status.set('failed');
      return;
    }
    this.#status.set('ready');
    this.#keep();
  }

  /** Check again after each wait: the page can close during a request. */
  #isClosed() {
    return this.#closed;
  }

  /** Stops asking the device. The page is gone. */
  close() {
    this.#closed = true;
    this.#edits.close();
    this.#queue.close();
    this.#stopReads();
  }

  select(track: number) {
    this.#selected.set(track);
    this.#reads?.script.refresh();
  }

  setOn(track: number, on: boolean) {
    this.#edits.setOn(track, on);
  }

  /**
   * Selects a generator. The device keeps its stored values, so none are sent.
   * They are unknown (`valuesKnown`) until the device answers.
   */
  setGenerator(track: number, name: string) {
    if (this.generator(name)) this.#edits.setGenerator(track, name);
  }

  /** Sets one parameter of the track's generator; the others are sent as shown. */
  setValue(track: number, index: number, value: number) {
    this.#edits.setValue(track, index, value);
  }

  /** The user holds a control of `track` (a slider). Device values do not replace it until `release`. */
  hold(track: number) {
    this.#edits.hold(track);
  }

  release(track: number) {
    this.#edits.release(track);
  }

  // The view of one track.

  #view(track: Track): TrackView {
    const shown: Shown = this.#edits.shown(track);
    const driven = this.#driven(track.track);
    return {
      track: track.track,
      ...shown,
      taken: this.#taken(track.track),
      mask: driven?.mask,
      trigs: this.#trigsOf(track.track),
      length: this.#trackTrigs(track.track)?.length ?? 0,
    };
  }

  #driven(track: number): Driven | undefined {
    return this.#state.get()?.driven.find((d) => d.track === track);
  }

  #trackTrigs(track: number) {
    const trigs = this.#trigs.get();
    return trigs === 'missing' ? undefined : trigs?.tracks[track];
  }

  #trigsOf(track: number): Uint8Array | undefined {
    const steps = this.#trackTrigs(track)?.steps;
    return steps?.length ? steps : undefined;
  }

  #takeTrigs(out: QueryOutcome<GetTrigsReply>) {
    if (out.ok) this.#trigs.set(out.value);
    else if (out.error.kind === 'unknown-method') this.#trigs.set('missing');
  }

  #taken(track: number): boolean {
    const taken = this.#state.get()?.taken;
    return taken !== undefined && ((taken >>> track) & 1) === 1;
  }

  #putDevice(track: Track) {
    this.#device.set((now) => now.map((t) => (t.track === track.track ? track : t)));
  }

  // Reading.

  async #load(): Promise<QueryError | undefined> {
    // the state first: it has the revision that the generators are read at
    const state = await this.#read(() => this.#service.getState({}));
    if (state.ok && !this.#isClosed()) this.#state.set(state.value);
    const device = await this.#readGenerators();
    if (this.#isClosed()) return undefined;
    if (!device.ok) return device.error;
    this.#putGenerators(device.value);
    // Read the trigs too, so the first view has the steps. The live queries handle a failure.
    const trigs = await this.#read(() => this.#service.getTrigs({}));
    if (!this.#isClosed()) this.#takeTrigs(trigs);
    return undefined;
  }

  /** All generators, then all tracks. */
  async #readGenerators(): Promise<QueryOutcome<Generators>> {
    const scriptsRevision = this.#state.get()?.scriptsRevision ?? 0;
    const declared = await readDeclared(this.#service, (run) => this.#read(run));
    if (!declared.ok) return declared;
    const tracks = await this.#readTracks();
    return tracks.ok ? { ok: true, value: { scriptsRevision, generators: declared.value, tracks: tracks.value } } : tracks;
  }

  /** Takes both at once, so that no value shows under a param of another script. */
  #putGenerators({ scriptsRevision, generators, tracks }: Generators) {
    batch(() => {
      this.#scriptsRevision = scriptsRevision;
      this.#generators.set(generators);
      this.#putTracks(tracks);
    });
    this.#reads?.script.refresh();
  }

  #read<T>(run: () => Promise<QueryOutcome<T>>) {
    return this.#queue.submit(PRIORITY.read, undefined, run);
  }

  /** All track pages as one answer. A changed revision starts again, at most a few times. */
  async #readTracks(): Promise<QueryOutcome<Tracks>> {
    for (let attempt = 0; attempt < 3; attempt++) {
      const tracks: Track[] = [];
      let revision = 0;
      let first = 0;
      let moved = false;
      for (;;) {
        const out = await this.#read(() => this.#service.getTracks({ firstTrack: first }));
        if (!out.ok) return out;
        if (tracks.length === 0) revision = out.value.revision;
        if (out.value.revision !== revision) {
          moved = true;
          break;
        }
        tracks.push(...out.value.tracks);
        if (out.value.next === 0 || out.value.tracks.length === 0) break;
        first = out.value.next;
      }
      if (!moved) return { ok: true, value: { revision, tracks } };
    }
    return { ok: false, error: { kind: 'busy' } };
  }

  #putTracks({ revision, tracks }: Tracks) {
    this.#tracksRevision = revision;
    this.#device.set(tracks);
    if (this.#selected.get() >= tracks.length) this.#selected.set(0);
    this.#reads?.script.refresh();
  }

  /** The reads that keep the open page up to date. A failed state read means the device is silent. */
  #keep() {
    // several requests, so only when the state has a new revision
    const device = this.#live.add<QueryOutcome<Tracks | Generators>>(
      () => (this.#scriptsChanged() ? this.#readGenerators() : this.#readTracks()),
      {
        value: (out) => {
          if (!out.ok) return;
          if ('generators' in out.value) this.#putGenerators(out.value);
          else this.#putTracks(out.value);
        },
      },
      { paused: () => !this.#scriptsChanged() && (this.#state.get()?.revision ?? this.#tracksRevision) === this.#tracksRevision },
    );
    const state = this.#live.add(
      () => this.#queue.submit(PRIORITY.poll, 'state', () => this.#service.getState({})),
      {
        value: (out) => {
          if (out.ok) this.#takeState(out.value);
          // an answer that is not a state, from a device that does answer
          else if (!this.#lost.get()) this.#endReading('silent');
        },
        lost: (lost) => this.#takeLost(lost),
      },
      { everyMs: POLL_MS },
    );
    const trigs = this.#live.add(
      () => this.#queue.submit(PRIORITY.poll, 'trigs', () => this.#service.getTrigs({})),
      { value: (out) => this.#takeTrigs(out) },
      { everyMs: POLL_MS },
    );
    const script = this.#live.add(() => this.#readSelectedScript(), {
      value: (out) => {
        if (out.ok && out.value) this.#coming.keep(out.value.scriptHash, out.value.bytes);
        else if (!out.ok && out.error.kind === 'unknown-method') this.#noScripts.set(true);
      },
    });
    this.#reads = { device, state, trigs, script };
  }

  #takeState(state: GetStateReply) {
    this.#state.set(state);
    if (state.scriptsReading !== READING.runs) this.#endReading(state.scriptsReading === READING.failed ? 'failed' : 'complete');
  }

  #takeLost(lost: boolean) {
    this.#lost.set(lost);
    if (!lost) {
      this.#stopLimit?.();
      this.#stopLimit = undefined;
    } else if (this.#waiting.size) this.#stopLimit ??= this.#clock.after(SILENT_MS, () => this.#endReading('silent'));
  }

  #endReading(end: ReadingEnd) {
    this.#stopLimit?.();
    this.#stopLimit = undefined;
    for (const resolve of this.#waiting) resolve(end);
    this.#waiting.clear();
  }

  #scriptsChanged(): boolean {
    return (this.#state.get()?.scriptsRevision ?? this.#scriptsRevision) !== this.#scriptsRevision;
  }

  /** The compiled script of the selected track's generator, when the page does not have it. */
  async #readSelectedScript(): ReturnType<typeof readScript> {
    const name = this.track()?.generator;
    const index = this.generators().findIndex((g) => g.name === name);
    const generator = this.generators()[index];
    if (!generator || this.#coming.has(generator.scriptHash)) return { ok: true, value: undefined };
    return readScript(this.#service, (run) => this.#queue.submit(PRIORITY.script, undefined, run), index);
  }

  #stopReads() {
    const reads = this.#reads;
    this.#reads = undefined;
    for (const read of Object.values(reads ?? {})) read.stop();
    this.#endReading('silent');
  }
}
