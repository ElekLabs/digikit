import type { Accessor } from 'solid-js';
import type { QueryError } from '@digi/module-ui';
import { cell } from './cell';
import type { Clock } from './clock';
import { queryErrorText } from './device-text';
import type { MantraService } from './mantra-service';
import { readDeclared, type Declared } from './declared';
import { type Driven, type GetStateReply, type PreviewReply, type Track } from './gen/mantra_pb.js';
import { PRIORITY, RequestQueue } from './request-queue';
import { TrackEdits, type Field, type Notice, type Shown } from './track-edits';
import { MAX_LENGTH } from './steps';

export type { Field, Notice };
export type { MantraService };

/** How often the open page asks the device for its small state. */
export const POLL_MS = 250;
/** How long to wait before asking again for a preview that failed (an error: a preview with no length is asked for again when the state says the length changed). */
const PREVIEW_RETRY_MS = 1000;
/** The next passes the page shows. */
export const PASSES_SHOWN = 8;

/** One track as the page shows it: what it shows (the device's values with the user's edit on top while it is being written), and the device's state of it. */
export interface TrackView extends Shown {
  track: number;
  /** On, but another module owns the track. */
  blocked: boolean;
  /** The step mask in force, while mantra drives the track. */
  mask: Uint8Array | undefined;
  /** The length in steps the sequencer gives the track now, while mantra drives it; undefined when it does not, 0 when the sequencer has none now. */
  length: number | undefined;
}

export type Status = 'loading' | 'ready' | 'failed';

/**
 * The state of the Mantra page and the one owner of its conversation with the device for reading: the generators, the tracks, a poll a few times a second and the preview of the selected track. The user's edits are
 * `TrackEdits`; the store lays them over what it read. The client and clock come in; the components read the accessors and call the verbs. `open` starts it and `close` ends it.
 */
export class MantraStore {
  readonly #service: MantraService;
  readonly #clock: Clock;
  readonly #queue: RequestQueue;
  readonly #edits: TrackEdits;

  readonly #status = cell<Status>('loading');
  readonly #failure = cell('');
  readonly #lost = cell(false);
  readonly #generators = cell<readonly Declared[]>([]);
  readonly #device = cell<readonly Track[]>([]);
  readonly #state = cell<GetStateReply | undefined>(undefined);
  readonly #selected = cell(0);
  readonly #preview = cell<{ track: number; reply: PreviewReply } | undefined>(undefined);
  /** The length each track had when the device last said (0 is not known). */
  readonly #lengths = cell<ReadonlyMap<number, number>>(new Map());

  #revision = 0;
  #opened = false;
  #closed = false;
  #visible = true;
  #fetching: Promise<void> | undefined;
  #fetchAgain = false;
  #pollTimer: (() => void) | undefined;
  #polling = false;
  #previewSig: string | undefined;
  #previewRetry: (() => void) | undefined;

  constructor(deps: { service: MantraService; clock: Clock; retryMs?: number }) {
    this.#service = deps.service;
    this.#clock = deps.clock;
    this.#queue = new RequestQueue(deps.clock, { retryMs: deps.retryMs });
    this.#edits = new TrackEdits({
      service: deps.service,
      queue: this.#queue,
      host: {
        device: (track) => this.#device.get().find((t) => t.track === track),
        revision: (track) => this.#device.get().find((t) => t.track === track)?.revision ?? 0,
        wrote: (revision, track) => {
          this.#revision = revision;
          if (track) this.#putDevice(track);
        },
        reread: () => this.#refetch(),
        settled: () => this.#refreshPreview(),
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
    return known === undefined || known === 0 ? MAX_LENGTH : known; // 0: the device has no length now
  }

  /** The next passes of the selected track from the one in force; none while the track is off, gone or not yet read. */
  passes(): { length: number; masks: Uint8Array[] } | undefined {
    const shown = this.#preview.get();
    if (!shown || shown.track !== this.selected() || !shown.reply.available) return undefined;
    return { length: shown.reply.length, masks: shown.reply.masks.slice(0, PASSES_SHOWN).map((mask) => mask.steps) };
  }

  /** What went wrong with a control of `track`, or what the device changed under it. */
  notice(track: number): Notice | undefined {
    return this.#edits.notice(track);
  }

  // What the user does.

  /** Starts reading. Safe to call again after a failure: it reads again. */
  async open() {
    if (this.#isClosed()) return;
    this.#opened = true;
    this.#status.set('loading');
    const failure = await this.#load();
    if (this.#isClosed()) return;
    if (failure) {
      this.#failure.set(failure);
      this.#status.set('failed');
      return;
    }
    this.#status.set('ready');
    this.#poll();
    this.#refreshPreview();
  }

  /** Asked again after each wait: the page can close while a request is out. */
  #isClosed() {
    return this.#closed;
  }

  /** Stops asking the device. The page is gone. */
  close() {
    this.#closed = true;
    this.#edits.close();
    this.#queue.close();
    this.#pollTimer?.();
    this.#pollTimer = undefined;
    this.#previewRetry?.();
    this.#previewRetry = undefined;
  }

  /** The page is shown or hidden: a hidden page stops polling and picks it up again when shown. */
  setVisible(visible: boolean) {
    if (this.#visible === visible) return;
    this.#visible = visible;
    if (!visible) {
      this.#pollTimer?.();
      this.#pollTimer = undefined;
    } else if (this.#opened && this.#status.get() === 'ready') {
      this.#poll();
    }
  }

  select(track: number) {
    this.#selected.set(track);
    this.#refreshPreview();
  }

  setOn(track: number, on: boolean) {
    this.#edits.setOn(track, on);
  }

  /** Chooses a generator: the device keeps what it stored for it, so the values are not sent, and they are not known (`valuesKnown`) until the device has answered. */
  setGenerator(track: number, name: string) {
    if (this.generator(name)) this.#edits.setGenerator(track, name);
  }

  /** Sets one parameter of the track's generator; the others are sent as shown. */
  setValue(track: number, index: number, value: number) {
    this.#edits.setValue(track, index, value);
  }

  /** The user has hold of a control of `track` (the pointer is down on a slider): the device's values do not replace the edit until `release`. */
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
    return { track: track.track, ...shown, blocked: this.#blocked(track.track), mask: driven?.mask, length: driven?.length };
  }

  #driven(track: number): Driven | undefined {
    return this.#state.get()?.driven.find((d) => d.track === track);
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
    const error = await this.#readTracks();
    if (error) return queryErrorText(error);
    // the state too, so the first thing the page shows already has the steps that play; a poll that fails here is the poll's business
    const state = await this.#read(() => this.#service.getState({}));
    if (state.ok && !this.#isClosed()) this.#state.set(state.value);
    return undefined;
  }

  #read<T>(run: () => Promise<{ ok: true; value: T } | { ok: false; error: QueryError }>) {
    return this.#queue.submit(PRIORITY.read, undefined, run);
  }

  /** Reads every page of tracks; a revision that moves between pages starts again. */
  async #readTracks(): Promise<QueryError | undefined> {
    for (let attempt = 0; attempt < 3; attempt++) {
      const tracks: Track[] = [];
      let revision = 0;
      let first = 0;
      let moved = false;
      for (;;) {
        const out = await this.#read(() => this.#service.getTracks({ firstTrack: first }));
        if (this.#isClosed()) return undefined;
        if (!out.ok) return out.error;
        if (tracks.length === 0) revision = out.value.revision;
        if (out.value.revision !== revision) {
          moved = true;
          break;
        }
        tracks.push(...out.value.tracks);
        if (out.value.next === 0 || out.value.tracks.length === 0) break;
        first = out.value.next;
      }
      if (moved) continue;
      this.#device.set(tracks);
      this.#revision = revision;
      if (this.#selected.get() >= tracks.length) this.#selected.set(0);
      return undefined;
    }
    return undefined;
  }

  /** Whether a read was asked for while one was going, and forgets it. */
  #takeFetchAgain() {
    const again = this.#fetchAgain;
    this.#fetchAgain = false;
    return again;
  }

  /** Reads the tracks again; asks while one read is going just make it run once more. */
  #refetch(): Promise<void> {
    if (this.#fetching) {
      this.#fetchAgain = true;
      return this.#fetching;
    }
    const run = (async () => {
      do await this.#readTracks();
      while (this.#takeFetchAgain() && !this.#isClosed());
    })().finally(() => {
      this.#fetching = undefined;
      if (!this.#isClosed()) this.#refreshPreview();
    });
    this.#fetching = run;
    return run;
  }

  // Polling: one small request, then the next after the pause, so they never pile up.

  #poll() {
    if (this.#isClosed() || !this.#visible || this.#polling || this.#pollTimer) return;
    this.#polling = true;
    void (async () => {
      const out = await this.#queue.submit(PRIORITY.poll, 'state', () => this.#service.getState({}));
      this.#polling = false;
      if (this.#isClosed()) return;
      if (out.ok) {
        this.#lost.set(false);
        this.#state.set(out.value);
        if (out.value.revision !== this.#revision) void this.#refetch();
        this.#refreshPreview();
      } else {
        this.#lost.set(true);
      }
      if (this.#visible) {
        this.#pollTimer = this.#clock.after(POLL_MS, () => {
          this.#pollTimer = undefined;
          this.#poll();
        });
      }
    })();
  }

  #refreshPreview() {
    if (this.#isClosed() || this.#status.get() !== 'ready') return;
    const track = this.#selected.get();
    const device = this.#device.get().find((t) => t.track === track);
    if (!device) {
      this.#previewSig = undefined;
      this.#preview.set(undefined);
      return;
    }
    // a track that is off or has no generator has no passes to show, but the device still says its length, which the page draws the ranges to
    const plays = device.on && !device.gone;
    const driven = this.#driven(track);
    // the length is in it: a length that appears or changes (also with the transport stopped) is the one thing that makes a preview with no length worth asking for again
    const sig = [track, plays, device.generator, device.values.join(','), driven?.pass, driven?.heard, driven?.length].join('|');
    if (sig === this.#previewSig) return;
    this.#previewSig = sig;
    void (async () => {
      const out = await this.#queue.submit(PRIORITY.preview, 'preview', () => this.#service.preview({ track, passes: PASSES_SHOWN }));
      if (this.#isClosed() || this.#previewSig !== sig) return;
      if (out.ok) {
        this.#preview.set({ track, reply: out.value });
        this.#lengths.set((now) => new Map(now).set(track, out.value.length));
        return;
      }
      // the request failed: ask again later
      this.#previewRetry?.();
      this.#previewRetry = this.#clock.after(PREVIEW_RETRY_MS, () => {
        this.#previewRetry = undefined;
        if (this.#previewSig === sig) this.#previewSig = undefined;
        this.#refreshPreview();
      });
    })();
  }
}
