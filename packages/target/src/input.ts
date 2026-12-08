/** A panel key or encoder: its name or its code. */
export type Key = string | number;

/** One input path. `tap` returns after the release has happened in emulated time. */
export interface Input {
  readonly name: 'panel' | 'probe' | 'remote';
  button(key: Key, down: boolean): Promise<void>;
  tap(key: Key, holdMs: number): Promise<void>;
  turn(encoder: Key, detents: number): Promise<void>;
}
