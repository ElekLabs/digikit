import { trace, traceEnabled, type Clock } from '@digi/dk-session';
import type { Input, KeyNames } from './input.ts';

/** The part of the daemon client the panel path calls. */
export interface PanelPort {
  inputButton(code: number, down: boolean): Promise<unknown>;
  inputTap(code: number, holdInstr: number): Promise<unknown>;
  inputTurn(encoder: number, detents: number): Promise<unknown>;
}

export interface PanelOptions {
  /** Guest instructions per emulated ms: converts the hold to the daemon's unit and its `release_at` back. */
  instrPerMs: number;
}

/** The daemon's virtual panel: `tap` schedules the release in the daemon and waits until emulated time passed it. */
export function panelInput(port: PanelPort, clock: Clock, keys: KeyNames, { instrPerMs }: PanelOptions): Input {
  return {
    name: 'panel',
    async button(key, down) {
      await port.inputButton(keys.button(key), down);
      if (traceEnabled) await trace('input', { op: 'button', key, down }, true);
    },
    async tap(key, holdMs) {
      const code = keys.button(key);
      try {
        const start = await clock.now();
        const reply = (await port.inputTap(code, Math.floor(holdMs * instrPerMs))) as
          { release_at?: number } | null | undefined;
        if (traceEnabled) await trace('input', { op: 'tap', key, holdMs }, true);
        const target = typeof reply?.release_at === 'number' ? reply.release_at / instrPerMs + 5 : start + holdMs + 5;
        while ((await clock.now()) < target) await clock.pause(20);
      } catch (error) {
        await port.inputButton(code, false).catch(() => {});
        throw error;
      }
    },
    async turn(enc, detents) {
      await port.inputTurn(keys.encoder(enc), detents);
      if (traceEnabled) await trace('input', { op: 'turn', key: enc, detents }, true);
    },
  };
}
