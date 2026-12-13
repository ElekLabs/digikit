import { panelInput, type PanelPort, type PanelOptions } from './panel-input.ts';
import { remoteInput, type RemotePort } from './remote-input.ts';
import type { Clock } from '@digi/dk-session';

/** A panel key or encoder: its name or its code. */
export type Key = string | number;

/** Names to panel codes of one device. The owner of the key table injects it, so this package holds no device data. */
export interface KeyNames {
  button(key: Key): number;
  encoder(key: Key): number;
}

/** What a remote request may carry: an abort signal and a time limit in ms (the remote path only; the panel path ignores them). */
export interface SendOptions {
  signal?: AbortSignal;
  ms?: number;
}

/** One input path. `tap` returns after the release has happened in emulated time. */
export interface Input {
  readonly name: 'panel' | 'probe' | 'remote';
  button(key: Key, down: boolean, options?: SendOptions): Promise<void>;
  /** Press, wait `holdMs` on the clock, release. The options apply to the press; the release is always sent, also when the press failed. */
  tap(key: Key, holdMs: number, options?: SendOptions): Promise<void>;
  turn(encoder: Key, detents: number, options?: SendOptions): Promise<void>;
}

/** The two backends. */
export const Input = {
  /** The emulator daemon's virtual panel. */
  panel: (port: PanelPort, clock: Clock, keys: KeyNames, options: PanelOptions): Input =>
    panelInput(port, clock, keys, options),
  /** digikit/remote through the session: works on the emulator and on hardware. */
  remote: (session: RemotePort, clock: Clock, keys: KeyNames, options: { stalledPolls?: number } = {}): Input =>
    remoteInput(session, clock, keys, options),
};
