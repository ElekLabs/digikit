import type { Accessor } from 'solid-js';
import type { LiveHandle, LiveQueries, QueryOutcome } from '@digi/module-ui';
import { cell } from './cell';
import type { Clock } from './clock';
import { queryErrorText } from './device-text';
import type { MantraService } from './mantra-service';
import { readDeclared, type Declared } from './declared';
import { type Driven, type GetStateReply, type GetTrigsReply, type PreviewReply, type Track } from './gen/mantra_pb.js';
import { PRIORITY, RequestQueue } from './request-queue';
import { TrackEdits, type Field, type Notice, type Shown } from './track-edits';
import { MAX_LENGTH } from './steps';

export type { Field, Notice };
export type { MantraService };

/** How often the page asks for the state: the steps change with the passes. */
export const POLL_MS = 250;
/** The next passes the page shows. */
export const PASSES_SHOWN = 8;

/** One track as the page shows it: device values, with the user's edit on top until written. */
export interface TrackView extends Shown {
  track: number;
  /** On, but another module has the track. */
  blocked: boolean;
  /** The picked steps, while mantra controls the track. */
  mask: Uint8Array | undefined;
  /** The trigs that are not muted. undefined when unknown. */
  trigs: Uint8Array | undefined;
  /** The track's length. undefined when mantra does not control it; 0 when unknown. */
  length: number | undefined;
}

export type Status = 'loading' | 'ready' | 'failed';

/** Every track, and the revision of all the settings they were read at. */
interface Tracks {
  revision: number;
  tracks: Track[];
}

/**
 * The Mantra page's state. It reads the device and keeps the data up to date.
 * It reads the generators once, then the state, the trigs, the preview and the tracks.
 * It reads the tracks again when the state has a new revision.
 * `TrackEdits` holds the user's edits, which the store shows over the read values.
 * `open` starts it and `close` ends it.
 */
export class MantraStore {
  readonly #service: MantraService;
  readonly #queue: RequestQueue;
  readonly #edits: TrackEdits;

  readonly #status = cell<Status>('loading');
  readonly #failure = cell('');
  readonly #lost = cell(false);
  readonly #generators = cell<readonly Declared[]>([]);
  readonly #device = cell<readonly Track[]>([]);
  readonly #state = cell<GetStateReply | undefined>(undefined);
  /** `missing`: the mantra on the device has no GetTrigs. */
  readonly #trigs = cell<GetTrigsReply | 'missing' | undefined>(undefined);
  readonly #selected = cell(0);
  readonly #preview = cell<{ track: number; reply: PreviewReply } | undefined>(undefined);
  /** The last known length of each track; 0 is unknown. */
  readonly #lengths = cell<ReadonlyMap<number, number>>(new Map());

  /** The revision the shown tracks were read at. */
  #tracksRevision = 0;

  readonly #live: LiveQueries;

  #closed = false;
  #reads: { tracks: LiveHandle; state: LiveHandle; trigs: LiveHandle; preview: LiveHandle } | undefined;

  constructor(deps: { service: MantraService; clock: Clock; live: LiveQueries; retryMs?: number }) {
    this.#service = deps.service;
    this.#live = deps.live;
    this.#queue = new RequestQueue(deps.clock, { retryMs: deps.retryMs });
    this.#edits = new TrackEdits({
      service: deps.service,
      queue: this.#queue,
      host: {
        device: (track) => this.#device.get().find((t) => t.track === track),
        revision: (track) => this.#device.get().find((t) => t.track === track)?.revision ?? 0,
        wrote: (_revision, track) => {
          if (track) this.#putDevice(track);
          // an older read must not replace this answer
          this.#reads?.tracks.refresh();
        },
        reread: async () => {
          const out = await this.#readTracks();
          if (out.ok && !this.#isClosed()) this.#putTracks(out.value);
          this.#reads?.tracks.refresh();
        },
        settled: () => this.#reads?.preview.refresh(),
      },
    });
  }

  // What the page reads.

  status: Accessor<Status> = () => this.#status.get();
  /** Why the page could not load, in a sentence. */
  failure: Accessor<string> = () => this.#failure.get();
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

  generator(name: string): Declared | undefined {
    return this.generators().find((g) => g.name === name);
  }

  /** The length of `track` in steps as the device last said, the longest a track can be before it has. */
  length(track: number): number {
    const known = this.#lengths.get().get(track);
    return known === undefined || known === 0 ? MAX_LENGTH : known; // 0: unknown now
  }

  /** The next passes of the selected track from the current one. None when off, missing, unread or with unknown trigs. */
  passes(): { length: number; masks: Uint8Array[]; trigs: Uint8Array } | undefined {
    const shown = this.#preview.get();
    if (!shown || shown.track !== this.selected() || !shown.reply.available) return undefined;
    const trigs = this.#trigsOf(shown.track);
    if (!trigs) return undefined;
    return { length: shown.reply.length, masks: shown.reply.masks.slice(0, PASSES_SHOWN).map((mask) => mask.steps), trigs };
  }

  /** Why the steps of the selected track cannot show: its trigs are not there. */
  trigsNote(): string | undefined {
    if (this.#trigs.get() === 'missing') return 'Update Mantra on the device to see the steps.';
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
    this.#reads?.preview.refresh();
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
      blocked: this.#blocked(track.track),
      mask: driven?.mask,
      trigs: this.#trigsOf(track.track),
      length: driven?.length,
    };
  }

  #driven(track: number): Driven | undefined {
    return this.#state.get()?.driven.find((d) => d.track === track);
  }

  #trigsOf(track: number): Uint8Array | undefined {
    const trigs = this.#trigs.get();
    const steps = trigs === 'missing' ? undefined : trigs?.tracks[track]?.steps;
    return steps?.length ? steps : undefined;
  }

  #takeTrigs(out: QueryOutcome<GetTrigsReply>) {
    if (out.ok) this.#trigs.set(out.value);
    else if (out.error.kind === 'unknown-method') this.#trigs.set('missing');
  }

  #blocked(track: number): boolean {
    const blocked = this.#state.get()?.blocked;
    return blocked !== undefined && ((blocked >>> track) & 1) === 1;
  }

  #putDevice(track: Track) {
    this.#device.set((now) => now.map((t) => (t.track === track.track ? track : t)));
  }

  // Reading.

  async #load(): Promise<string | undefined> {
    const declared = await readDeclared(this.#service, (run) => this.#read(run));
    if (this.#isClosed()) return undefined;
    if (!declared.ok) return queryErrorText(declared.error);
    this.#generators.set(declared.value);
    const tracks = await this.#readTracks();
    if (this.#isClosed()) return undefined;
    if (!tracks.ok) return queryErrorText(tracks.error);
    this.#putTracks(tracks.value);
    // Read the state and the trigs too, so the first view has the steps.
    // The live queries handle a failure.
    const state = await this.#read(() => this.#service.getState({}));
    if (state.ok && !this.#isClosed()) this.#state.set(state.value);
    const trigs = await this.#read(() => this.#service.getTrigs({}));
    if (!this.#isClosed()) this.#takeTrigs(trigs);
    return undefined;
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
  }

  /** The reads that keep the open page up to date. A failed state read means the device is silent. */
  #keep() {
    const tracks = this.#live.add(
      () => this.#readTracks(),
      {
        value: (out) => {
          if (out.ok) this.#putTracks(out.value);
        },
      },
      // several requests, so only when the state has a new revision
      { paused: () => (this.#state.get()?.revision ?? this.#tracksRevision) === this.#tracksRevision },
    );
    const state = this.#live.add(
      () => this.#queue.submit(PRIORITY.poll, 'state', () => this.#service.getState({})),
      {
        value: (out) => {
          if (out.ok) this.#state.set(out.value);
        },
        lost: (lost) => this.#lost.set(lost),
      },
      { everyMs: POLL_MS },
    );
    const trigs = this.#live.add(
      () => this.#queue.submit(PRIORITY.poll, 'trigs', () => this.#service.getTrigs({})),
      { value: (out) => this.#takeTrigs(out) },
      { everyMs: POLL_MS },
    );
    const preview = this.#live.add(() => this.#readPreview(), {
      value: (out) => {
        if (!out.ok) return;
        const { track, reply } = out.value;
        this.#preview.set({ track, reply });
        this.#lengths.set((now) => new Map(now).set(track, reply.length));
      },
    });
    this.#reads = { tracks, state, trigs, preview };
  }

  async #readPreview(): Promise<QueryOutcome<{ track: number; reply: PreviewReply }>> {
    const track = this.#selected.get();
    const out = await this.#queue.submit(PRIORITY.preview, 'preview', () => this.#service.preview({ track, passes: PASSES_SHOWN }));
    return out.ok ? { ok: true, value: { track, reply: out.value } } : out;
  }

  #stopReads() {
    const reads = this.#reads;
    this.#reads = undefined;
    for (const read of reads ? [reads.tracks, reads.state, reads.trigs, reads.preview] : []) read.stop();
  }
}
