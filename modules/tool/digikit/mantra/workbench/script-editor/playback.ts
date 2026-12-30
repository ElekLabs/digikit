import type { Clock } from '../clock';

/** A pass and a step in it, each from 0. */
export interface Position {
  pass: number;
  step: number;
}

/** What the playback plays. */
export interface PlayedTrack {
  /** in beats per minute */
  tempo(): number;
  /** Starts a pass and gives its length, or nothing if there is no such pass. */
  take(pass: number): number | undefined;
  /** The playback stopped. */
  release(): void;
}

/** A step is a sixteenth note. */
export const stepMs = (tempo: number) => 15_000 / tempo;

/**
 * The most steps that one late timer moves. After a longer stop (a hidden tab, a computer that slept), the playback
 * goes on from its place.
 */
export const MOST_LATE_STEPS = 64;

/** Moves a position along the steps in time, one pass after the other, until stop. */
export class Playback {
  readonly #clock: Clock;
  readonly #track: PlayedTrack;
  readonly #moved: (at: Position | undefined) => void;
  #at: Position | undefined;
  #length = 0;
  /** when the next step comes */
  #next = 0;
  #cancel: (() => void) | undefined;

  constructor(clock: Clock, track: PlayedTrack, moved: (at: Position | undefined) => void) {
    this.#clock = clock;
    this.#track = track;
    this.#moved = moved;
  }

  play(): void {
    if (this.#at) return;
    const length = this.#track.take(0);
    if (length === undefined) return;
    this.#length = length;
    this.#at = { pass: 0, step: 0 };
    this.#next = this.#clock.now() + stepMs(this.#track.tempo());
    this.#moved(this.#at);
    this.#wait();
  }

  stop(): void {
    if (!this.#at) return;
    this.close();
    this.#at = undefined;
    this.#track.release();
    this.#moved(undefined);
  }

  close(): void {
    this.#cancel?.();
    this.#cancel = undefined;
  }

  #wait(): void {
    this.#cancel = this.#clock.after(Math.max(0, this.#next - this.#clock.now()), () => this.#tick());
  }

  #tick(): void {
    const now = this.#clock.now();
    const ms = stepMs(this.#track.tempo());
    // a timer can come a little early
    let due = Math.max(1, Math.floor((now - this.#next) / ms) + 1);
    if (due > MOST_LATE_STEPS) {
      due = 1;
      this.#next = now;
    }
    let { pass, step } = this.#at!;
    for (; due > 0; due--) {
      this.#next += ms;
      if (++step < this.#length) continue;
      step = 0;
      const length = this.#track.take(++pass);
      if (length === undefined) return this.stop();
      this.#length = length;
    }
    this.#at = { pass, step };
    this.#moved(this.#at);
    this.#wait();
  }
}
