/** The run of the script in the preview: the pass to show, the position while it plays and why it stopped. */
import type { ScriptVm } from '@digi/script-lang';
import { untrack } from 'solid-js';
import { cell } from '../cell';
import type { Clock } from '../clock';
import { Playback, type Position } from './playback';
import { makePass, passUpTo, type Made, type PassInputs, type RunPass } from './preview-passes';
import type { Script } from './script-check';

const NONE: Made = { number: 0, pass: undefined };

export class ScriptRun {
  readonly #vm = cell<ScriptVm | undefined>(undefined);
  readonly #shown = cell<Made>(NONE);
  readonly #failure = cell<string | undefined>(undefined);
  readonly #position = cell<Position | undefined>(undefined);
  readonly #playback: Playback;
  #source: { run: RunPass; inputs: PassInputs } | undefined;
  /** the pass that the user asked for; a failure can show an earlier one */
  #asked = 0;

  constructor(clock: Clock, tempo: () => number, interpreter: () => Promise<ScriptVm>) {
    this.#playback = new Playback(
      clock,
      { tempo, take: (number) => this.#take(number), release: () => this.#release() },
      this.#position.set,
    );
    interpreter().then(this.#vm.set, () => this.#failure.set('The preview could not start.'));
  }

  /** The number of the pass to show, from 0. */
  number(): number {
    return this.#shown.get().number;
  }

  pass() {
    return this.#shown.get().pass;
  }

  position(): Position | undefined {
    return this.#position.get();
  }

  failure(): string | undefined {
    return this.#failure.get();
  }

  /**
   * Takes a new script, length, trigs or params. The pass that plays does not change. Reactive: an effect that calls
   * this runs again when the interpreter is ready.
   */
  use(script: Script | undefined, inputs: PassInputs): void {
    const vm = this.#vm.get();
    if (!vm || !script) return;
    untrack(() => {
      if (vm.load(script.bytes) !== null) return this.#refuse();
      this.#source = { run: (given) => vm.run(given), inputs };
      this.#failure.set(undefined);
      if (!this.position()) this.#show(this.#asked);
    });
  }

  /** Shows the pass `by` passes from the one shown. Has no effect while it plays. */
  choose(by: number): void {
    if (this.position()) return;
    this.#asked = Math.max(0, this.number() + by);
    this.#show(this.#asked);
  }

  /** Plays from the first pass. */
  play(): void {
    this.#failure.set(undefined);
    this.#playback.play();
  }

  stop(): void {
    this.#playback.stop();
  }

  close(): void {
    this.#playback.close();
  }

  #refuse(): void {
    this.#source = undefined;
    this.#failure.set('The preview cannot read this script.');
    if (!this.position()) this.#shown.set(NONE);
  }

  #show(number: number): void {
    const made = this.#source ? passUpTo(this.#source.run, this.#source.inputs, number) : NONE;
    this.#shown.set(made);
    this.#failure.set(made.failure);
  }

  /** The sequencer starts pass `number`: the first pass, or the one after the pass shown. */
  #take(number: number): number | undefined {
    if (!this.#source) return undefined;
    const previous = number === 0 ? '' : this.pass()!.steps;
    const made = makePass(this.#source.run, this.#source.inputs, number, previous);
    if (made.pass) this.#shown.set(made);
    else this.#failure.set(made.failure);
    return made.pass?.length;
  }

  /** Shows the first pass again. A failure that stopped the sequencer stays. */
  #release(): void {
    const failure = this.failure();
    this.#asked = 0;
    this.#show(0);
    if (failure) this.#failure.set(failure);
  }
}
