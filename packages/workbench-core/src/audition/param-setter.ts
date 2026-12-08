// Set one firmware parameter to an exact value by turning an encoder and reading the value back (the closed loop that every
// `set-send` and `set-param` step plays). Self-contained on purpose: no import from this package, every dependency is an
// argument (`ParamSetterPort`), so it moves unchanged into the target layer (docs/plans/target-layer.md).

/** What the setter needs from a target. `signal` is the caller's abort. */
export interface ParamSetterPort {
  /** One encoder turn (REMOTE_TURN, `Input.turn`): the detents the firmware took, 0 when it took none. */
  turn(encoder: number, detents: number, signal: AbortSignal): Promise<number>;
  /** The raw word now. Throws when the observation stopped or was replaced (a new generation). */
  read(): Promise<number>;
  /** Waits for the firmware's own report of a change of the raw word away from `from` in `direction`; returns when it came or after the port's own bound. */
  changed(from: number, direction: number): Promise<void>;
  /** Lets the firmware settle after a turn. */
  settle(): Promise<void>;
}

export interface ParamSetterOptions {
  encoder: number;
  /** The raw word as the value the caller sets (`raw >> 8` for a send and the probe fixture's PROBE). Throws when the word is not a value of this parameter. */
  value(raw: number): number;
  /** Names the parameter in errors (`FX send`). */
  name: string;
  /** Appended to the error of an encoder that moves nothing (where the user should be). */
  hint?: string;
  /** Throws to stop (the caller's own guard: target changed, aborted); called before every turn. */
  check?(): void;
  /** Turns before the setter gives up (default 64). */
  maxTurns?: number;
}

export const PARAM_SETTER_MAX_TURNS = 64;
/** Stationary turns, accepted by the firmware but with no change published, before the encoder is declared dead. */
const STATIONARY_LIMIT = 4;
/**
 * Stationary turns allowed before the first change of a `set`: the firmware's encoder filter swallows the first counts after an idle
 * time or a page change (finding 03, the lead-in) and shows the value instead of changing it, so these turns are not yet a dead encoder.
 */
const WAKE_LIMIT = 12;
/** The step grows by a power of two per stationary turn up to this exponent (4, 4, 4, then 8). */
const MAX_BACKOFF = 3;

export class ParamSetter {
  readonly #port: ParamSetterPort;
  readonly #options: ParamSetterOptions;
  #target: number | undefined;
  #observed: number | undefined;

  constructor(port: ParamSetterPort, options: ParamSetterOptions) {
    this.#port = port;
    this.#options = options;
  }

  /** The value the last `set` aimed at. */
  get target(): number | undefined {
    return this.#target;
  }

  /** The last value read back. */
  get observed(): number | undefined {
    return this.#observed;
  }

  /** Reads the parameter now. */
  async read(): Promise<number> {
    this.#observed = this.#options.value(await this.#port.read());
    return this.#observed;
  }

  /** Turns until the observed value is `value` (at most `maxTurns` turns) and returns it. Throws with the value reached otherwise. */
  async set(value: number, signal: AbortSignal): Promise<number> {
    const { encoder, name, hint, check, maxTurns = PARAM_SETTER_MAX_TURNS } = this.#options;
    this.#target = value;
    let raw = await this.#port.read();
    let observed = (this.#observed = this.#options.value(raw));
    let stationary = 0;
    let moved = false;
    for (let turn = 0; turn < maxTurns && observed !== value; turn++) {
      check?.();
      signal.throwIfAborted();
      const delta = value - observed;
      const direction = Math.sign(delta);
      // Some firmware accumulates small encoder events before publishing a change.
      const maximum = turn === 0 ? 8 : 24;
      const step = Math.max(2 ** Math.min(stationary, MAX_BACKOFF), Math.min(maximum, Math.abs(delta) * 4));
      const accepted = await this.#port.turn(encoder, direction * step, signal);
      if (accepted !== 0) await this.#port.changed(raw, direction);
      await this.#port.settle();
      check?.();
      const next = await this.#port.read();
      stationary = next === raw && accepted !== 0 ? stationary + 1 : 0;
      if (next !== raw) moved = true;
      // the wake allowance covers only the lead-in before the first observed change; after it the limit is STATIONARY_LIMIT, also after a mid-set page change
      if (stationary === (moved ? STATIONARY_LIMIT : WAKE_LIMIT))
        throw new Error(`The encoder did not change the observed ${name}.${hint ? ` ${hint}` : ''}`);
      raw = next;
      observed = this.#observed = this.#options.value(raw);
    }
    if (observed !== value) throw new Error(`${name} reached ${observed}, expected ${value}.`);
    return observed;
  }
}
