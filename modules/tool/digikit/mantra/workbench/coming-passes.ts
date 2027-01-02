/** The coming passes of one track, made by its script on the page from the pass that plays. */
import { cell } from './cell';
import type { ScriptVm } from './script-editor/interpreter';
import { makePass, type PassInputs } from './script-editor/preview-passes';
import { inMask, passName } from './steps';

/** What the passes are made from. */
export interface ComingInputs {
  /** `Generator.script_hash` of the track's script */
  scriptHash: number;
  track: number;
  length: number;
  values: readonly number[];
  trigs: Uint8Array;
  /** the pass that plays, as `GetState` gives it */
  now: { pass: number; mask: Uint8Array; scriptHash: number };
}

export interface Coming {
  /** the steps of the pass that plays, then of each coming pass */
  masks: Uint8Array[];
  /** why a pass could not run, as page text */
  failure?: string;
}

const flags = (mask: Uint8Array, length: number) => Array.from({ length }, (_, step) => inMask(mask, step));

/** `count` passes from the one that plays. */
export function passesFrom(vm: ScriptVm, bytes: Uint8Array, inputs: ComingInputs, count: number): Coming {
  const { now, length, track } = inputs;
  const playing = now.mask;
  const masks = [playing];
  if (vm.load(bytes) !== null) return { masks, failure: 'The page cannot read this script.' };
  const given: PassInputs = { length, track, params: [...inputs.values], trigs: flags(inputs.trigs, length) };
  // `ctx.previous` is empty when another script made the steps that play
  let previous = now.scriptHash === inputs.scriptHash ? flags(playing, length).map((on) => (on ? 'x' : '.')).join('') : '';
  for (let ahead = 1; ahead < count; ahead++) {
    const made = makePass((run) => vm.run(run), given, now.pass + ahead, previous);
    if (!made.pass) return { masks, failure: `${passName(ahead)} stopped: ${made.why}.` };
    masks.push(made.pass.mask);
    previous = made.pass.steps;
  }
  return { masks };
}

/**
 * Keeps the compiled scripts and the last passes. The interpreter loads when passes are first asked for.
 * The passes are made again only when an input changes.
 */
export class ComingPasses {
  readonly #load: () => Promise<ScriptVm>;
  readonly #vm = cell<ScriptVm | 'failed' | undefined>(undefined);
  readonly #scripts = cell<ReadonlyMap<number, Uint8Array>>(new Map());
  readonly #count: number;
  #asked = false;
  #made: { key: string; coming: Coming } | undefined;

  constructor(interpreter: () => Promise<ScriptVm>, count: number) {
    this.#load = interpreter;
    this.#count = count;
  }

  has(scriptHash: number): boolean {
    return this.#scripts.get().has(scriptHash);
  }

  keep(scriptHash: number, bytes: Uint8Array): void {
    this.#scripts.set((now) => new Map(now).set(scriptHash, bytes));
  }

  /** None while the script or the interpreter is not there yet. Reactive. */
  of(inputs: ComingInputs): Coming | undefined {
    const bytes = this.#scripts.get().get(inputs.scriptHash);
    if (!bytes) return undefined;
    const vm = this.#vm.get();
    if (vm === 'failed') return { masks: [], failure: 'The page cannot make the next passes.' };
    if (!vm) {
      this.#start();
      return undefined;
    }
    const key = JSON.stringify(inputs, (_, value: unknown) => (value instanceof Uint8Array ? value.join() : value));
    if (this.#made?.key !== key) this.#made = { key, coming: passesFrom(vm, bytes, inputs, this.#count) };
    return this.#made.coming;
  }

  #start(): void {
    if (this.#asked) return;
    this.#asked = true;
    this.#load().then(this.#vm.set, () => this.#vm.set('failed'));
  }
}
