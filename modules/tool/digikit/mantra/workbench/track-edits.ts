import type { QueryOutcome } from '@digi/module-ui';
import { cell } from './cell';
import { queryErrorText } from './device-text';
import type { Declared } from './declared';
import type { SetTrackReply, Track } from './gen/mantra_pb.js';
import { PRIORITY, type RequestQueue } from './request-queue';
import type { MantraService } from './mantra-service';

/** A control of the track's details, named so a failure shows next to it. */
export type Field = 'on' | 'generator' | number;

export interface Notice {
  field: Field;
  /** `error`: the write failed, and the device value is back. `changed`: the device changed the track. */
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
  /** False after a new generator until the device answers. Do not show or edit `values` then. */
  valuesKnown: boolean;
}

interface Draft {
  on: boolean;
  generator: string;
  gone: boolean;
  /** The values to write, by param name. Without them the device keeps its values. */
  values: Readonly<Record<string, number>> | undefined;
  field: Field;
  version: number;
}

/** What the edits need of the store around them. */
export interface EditHost {
  /** The device's track, as last read. */
  device(track: number): Track | undefined;
  /** The generator as the page last read it. */
  declared(name: string): Declared | undefined;
  /** The device answered a write with the track it now holds. */
  wrote(track: Track | undefined): void;
  /** Reads the tracks again; resolves when the device's values are in. */
  reread(): Promise<void>;
}

/**
 * The user's edits of tracks, and their writes.
 * An edit shows at once over the device values. Writes run one at a time for each track.
 * The draft goes when the device values have caught up. A failed write drops the draft, with a note.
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
    const draft = this.#drafts.get().get(track.track);
    if (!draft) return { on: track.on, generator: track.generator, gone: track.gone, values: track.values, valuesKnown: true };
    const { on, generator, gone, values: edited } = draft;
    // the device holds the values of its own generator only
    const held = generator === track.generator;
    const valuesKnown = held || edited !== undefined;
    const params = valuesKnown ? (this.#host.declared(generator)?.params ?? []) : [];
    const values = params.map((p, i) => edited?.[p.name] ?? (held ? track.values[i] : undefined) ?? p.defaultValue);
    return { on, generator, gone, values, valuesKnown };
  }

  /** What went wrong with a control of `track`, or what the device changed under it. */
  notice(track: number): Notice | undefined {
    return this.#notices.get().get(track);
  }

  /** Asked again after each wait: the page can close while a request waits. */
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

  /** Selects a generator. No values are sent, and they are unknown until the device answers. */
  setGenerator(track: number, name: string) {
    this.#edit(track, 'generator', { generator: name, gone: false, values: undefined });
  }

  /** Sets one param. Sends nothing while the values are unknown, as the user never saw them. */
  setValue(track: number, index: number, value: number) {
    const device = this.#host.device(track);
    if (!device) return;
    const shown = this.shown(device);
    const params = this.#host.declared(shown.generator)?.params ?? [];
    if (!shown.valuesKnown || !params[index]) return;
    // all shown values are written, the others as they are
    const values = Object.fromEntries(params.map((p, i) => [p.name, i === index ? value : shown.values[i]!]));
    this.#edit(track, index, { values });
  }

  /** The user holds a control of `track`. Device values do not replace the edit until `release`. */
  hold(track: number) {
    this.#held.set(track, (this.#held.get(track) ?? 0) + 1);
  }

  release(track: number) {
    const n = (this.#held.get(track) ?? 0) - 1;
    if (n > 0) this.#held.set(track, n);
    else this.#held.delete(track);
    if (n <= 0 && !this.#queued.has(track) && !this.#inflight.has(track)) this.#dropDraft(track);
  }

  #edit(track: number, field: Field, patch: Partial<Pick<Draft, 'on' | 'generator' | 'gone' | 'values'>>) {
    const device = this.#host.device(track);
    if (!device) return;
    const previous = this.#drafts.get().get(track);
    const { on, generator, gone } = previous ?? device;
    const draft: Draft = { on, generator, gone, values: previous?.values, ...patch, field, version: ++this.#versions };
    // Queue the write before the draft shows: a control that then goes away releases its hold,
    // and it must find the write queued.
    const waiting = this.#queued.has(track); // the queued write sends the newest draft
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
      // another writer may have changed the track: read again
      void this.#host.reread();
    }
  }

  /** Writes the draft. It takes the reply's revision before the next request, which needs it. */
  async #send(track: number, draft: Draft): Promise<QueryOutcome<SetTrackReply | undefined>> {
    const out = await this.#service.setTrack({
      track,
      on: draft.on,
      generator: draft.generator,
      values: Object.entries(draft.values ?? {}).map(([name, value]) => ({ name, value })),
      revision: this.#host.device(track)?.revision ?? 0,
    });
    if (out.ok && !this.#isClosed()) this.#host.wrote(out.value.track);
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
