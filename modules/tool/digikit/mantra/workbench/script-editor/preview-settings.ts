import { MAX_LIST, type ParamDecl } from '@digi/script-lang';
import { cell } from '../cell';

/** A trig on each beat, so that a script which reads the trigs has an effect at the start. */
const START_LENGTH = 16;
const START_TRIGS = [0, 4, 8, 12];
const START_TEMPO = 120;

/** In beats per minute. */
export const TEMPO = { min: 40, max: 300 };

/** The track length, the trigs, the tempo and the param values that the user sets for the preview. */
export class PreviewSettings {
  readonly #length = cell(START_LENGTH);
  readonly #tempo = cell(START_TEMPO);
  readonly #trigs = cell<readonly boolean[]>(Array.from({ length: MAX_LIST }, (_, step) => START_TRIGS.includes(step)));
  readonly #values = cell<ReadonlyMap<string, number>>(new Map());

  length(): number {
    return this.#length.get();
  }

  setLength(length: number): void {
    this.#length.set(length);
  }

  tempo(): number {
    return this.#tempo.get();
  }

  /** Limits the value to the range. A value that is no number changes nothing. */
  setTempo(tempo: number): void {
    if (Number.isFinite(tempo)) this.#tempo.set(Math.min(Math.max(Math.round(tempo), TEMPO.min), TEMPO.max));
  }

  trigs(): readonly boolean[] {
    return this.#trigs.get();
  }

  toggle(step: number): void {
    this.#trigs.set(this.trigs().map((on, i) => (i === step ? !on : on)));
  }

  /** The largest value of the param on a track of this length. */
  largest(param: ParamDecl): number {
    return param.max === 'length' ? this.length() : param.max;
  }

  /** The user's value or the default, limited to the range. The user's value stays, for a longer track. */
  value(param: ParamDecl): number {
    const set = this.#values.get().get(param.name) ?? param.def;
    return Math.min(Math.max(set, param.min), this.largest(param));
  }

  setValue(name: string, value: number): void {
    this.#values.set(new Map(this.#values.get()).set(name, value));
  }
}
