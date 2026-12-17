import type { QueryOutcome } from '@digi/module-ui';
import { cell } from './cell';
import { queryErrorText } from './device-text';
import type { SetTrackReply, Track } from './gen/mantra_pb.js';
import { PRIORITY, type RequestQueue } from './request-queue';
import type { MantraService } from './mantra-service';

/** A control of the track's details, named so a failure shows next to it. */
export type Field = 'on' | 'generator' | number;

export interface Notice {
  field: Field;
  /** `error`: the write failed and the control went back to the device's value; `changed`: the device had changed the track, its values are shown. */
  kind: 'error' | 'changed';
  text: string;
}

/** What a track shows: the device's values with the user's edit on top while it is being written. */
export interface Shown {
  on: boolean;
  /** The chosen generator's name; empty when the generator is gone. */
  generator: string;
  /** The stored generator is not in this module. */
  gone: boolean;
  /** The generator's parameter values, in the order it declares them. */
  values: readonly number[];
  /** The values are the device's or the user's. False after a generator was chosen and until the device has answered with what it stored for it: `values` are not to be shown or edited then. */
  valuesKnown: boolean;
}

interface Draft extends Shown {
  /** The values are the user's (sent whole); false after only a generator was chosen, or only the switch was turned (the device keeps what it stored). */
  given: boolean;
  field: Field;
  version: number;
}

/** What the edits need of the store around them. */
export interface EditHost {
  /** The device's track, as last read. */
  device(track: number): Track | undefined;
  /** The revision of `track` the page last saw: the next write of it names it. */
  revision(track: number): number;
  /** The device answered a write: its revision and the track it now holds. */
  wrote(revision: number, track: Track | undefined): void;
  /** Reads the tracks again; resolves when the device's values are in. */
  reread(): Promise<void>;
  /** A write finished: what the page derives from the settings (the preview) is stale. */
  settled(): void;
}

/**
 * The user's edits of tracks and the one owner of their writes: a change shows at once as a draft over the device's values and is written in the
 * background, one write per track at a time (a drag queues one write, not fifty), and the draft goes when the device's own values have caught up.
 * A failure drops the draft and says so next to the control; a track another writer changed shows the device's values and says so.
 */
export class TrackEdits {
  readonly #service: MantraService;
  readonly #queue: RequestQueue;
  readonly #host: EditHost;

  readonly #drafts = cell<ReadonlyMap<number, Draft>>(new Map());
  readonly #notices = cell<ReadonlyMap<number, Notice>>(new Map());

  #closed = false;
  #versions = 0;
  readonly #held = new Map<number, number>();
  readonly #queued = new Set<number>();
  /** The version of the draft being written, by track. */
  readonly #inflight = new Map<number, number>();

  constructor(deps: { service: MantraService; queue: RequestQueue; host: EditHost }) {
    this.#service = deps.service;
    this.#queue = deps.queue;
    this.#host = deps.host;
  }

  /** What `track` shows: the draft over the device's values. */
  shown(track: Track): Shown {
    return this.#drafts.get().get(track.track) ?? { on: track.on, generator: track.generator, gone: track.gone, values: track.values, valuesKnown: true };
  }

  /** What went wrong with a control of `track`, or what the device changed under it. */
  notice(track: number): Notice | undefined {
    return this.#notices.get().get(track);
  }

  /** Asked again after each wait: the page can close while a request is out. */
  #isClosed() {
    return this.#closed;
  }

  /** The page is gone: nothing more is written or shown. */
  close() {
    this.#closed = true;
  }

  setOn(track: number, on: boolean) {
    this.#edit(track, 'on', { on });
  }

  /** Chooses a generator: the device keeps what it stored for it, so the values are not sent; they are not known until the device answers. */
  setGenerator(track: number, name: string) {
    this.#edit(track, 'generator', { generator: name, gone: false, values: [], given: false, valuesKnown: false });
  }

  /** Sets one parameter of the track's generator; the others are sent as shown. Nothing is sent while the values are not known: they were never shown. */
  setValue(track: number, index: number, value: number) {
    const device = this.#host.device(track);
    if (!device) return;
    const shown = this.shown(device);
    if (!shown.valuesKnown) return;
    const values = [...shown.values];
    values[index] = value;
    this.#edit(track, index, { values, given: true });
  }

  /** The user has hold of a control of `track` (the pointer is down on a slider): the device's values do not replace the edit until `release`. */
  hold(track: number) {
    this.#held.set(track, (this.#held.get(track) ?? 0) + 1);
  }

  release(track: number) {
    const n = (this.#held.get(track) ?? 0) - 1;
    if (n > 0) this.#held.set(track, n);
    else this.#held.delete(track);
    if (n <= 0 && !this.#queued.has(track) && !this.#inflight.has(track)) this.#dropDraft(track);
  }

  #edit(track: number, field: Field, patch: Partial<Pick<Draft, 'on' | 'generator' | 'gone' | 'values' | 'given' | 'valuesKnown'>>) {
    const device = this.#host.device(track);
    if (!device) return;
    const view = this.shown(device);
    const previous = this.#drafts.get().get(track);
    const draft: Draft = {
      on: patch.on ?? view.on,
      generator: patch.generator ?? view.generator,
      gone: patch.gone ?? view.gone,
      values: patch.values ?? [...view.values],
      given: patch.given ?? previous?.given ?? false,
      valuesKnown: patch.valuesKnown ?? previous?.valuesKnown ?? true,
      field,
      version: ++this.#versions,
    };
    // the write is queued before the draft shows: what the page does as the draft appears (a control that goes away lets go of its hold) must find the edit waiting to be written
    const waiting = this.#queued.has(track); // the waiting write reads the newest draft when it is sent
    this.#queued.add(track);
    this.#setDraft(track, draft);
    this.#setNotice(track, undefined);
    if (!waiting) void this.#write(track);
  }

  async #write(track: number) {
    let sent: Draft | undefined;
    const outcome = await this.#queue.submit(PRIORITY.edit, `set:${track}`, () => {
      this.#queued.delete(track);
      sent = this.#drafts.get().get(track);
      if (!sent) return Promise.resolve({ ok: true, value: undefined } as QueryOutcome<undefined>);
      this.#inflight.set(track, sent.version);
      return this.#send(track, sent);
    });
    if (!sent) return;
    if (this.#inflight.get(track) === sent.version) this.#inflight.delete(track);
    if (this.#isClosed()) return;
    const current = this.#drafts.get().get(track);
    const newer = current !== undefined && current.version !== sent.version;
    if (!outcome.ok) {
      if (!newer) this.#dropDraft(track);
      this.#setNotice(track, { field: sent.field, kind: 'error', text: queryErrorText(outcome.error) });
      void this.#host.reread();
      return;
    }
    const reply = outcome.value;
    if (!reply) return;
    if (reply.changed) {
      // someone else changed the track: show what the device holds
      await this.#host.reread();
      if (this.#isClosed()) return;
      if (this.#drafts.get().get(track)?.version === sent.version) this.#dropDraft(track, true);
      this.#setNotice(track, { field: sent.field, kind: 'changed', text: 'This track was changed on the device. Its settings are shown.' });
    } else {
      if (!newer && !this.#held.has(track)) this.#dropDraft(track);
      // a newer draft that waits for the values of a generator now has them: the device's answer holds what it stored
      if (newer && !current.valuesKnown && reply.track?.generator === current.generator) {
        this.#setDraft(track, { ...current, values: reply.track.values, valuesKnown: true });
      }
      // a write may have met another writer's change; reading again is the only way to know
      void this.#host.reread();
    }
    this.#host.settled();
  }

  /** Writes the draft and takes the reply's revision and track before the next request is sent: that one must carry the revision this one made. */
  async #send(track: number, draft: Draft): Promise<QueryOutcome<SetTrackReply | undefined>> {
    const out = await this.#service.setTrack({
      track,
      on: draft.on,
      generator: draft.generator,
      values: draft.given ? [...draft.values] : [],
      revision: this.#host.revision(track),
    });
    if (out.ok && !this.#isClosed()) this.#host.wrote(out.value.revision, out.value.track);
    return out;
  }

  #setDraft(track: number, draft: Draft | undefined) {
    this.#drafts.set((now) => {
      const next = new Map(now);
      if (draft) next.set(track, draft);
      else next.delete(track);
      return next;
    });
  }

  #dropDraft(track: number, force = false) {
    if (!force && (this.#held.has(track) || this.#queued.has(track) || this.#inflight.has(track))) return;
    this.#setDraft(track, undefined);
  }

  #setNotice(track: number, notice: Notice | undefined) {
    this.#notices.set((now) => {
      const next = new Map(now);
      if (notice) next.set(track, notice);
      else next.delete(track);
      return next;
    });
  }
}
