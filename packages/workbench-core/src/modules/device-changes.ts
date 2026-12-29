// The watch on the selected target: has its module set changed, or has it booted again, since the last look? It asks for one number and the
// block clock a few times a second; who shows something read from the device reads it again when `count` moves. No module takes part: the
// runtime's loader keeps the number.
import { createComputed, createMemo, createRoot, createSignal, untrack } from 'solid-js';
import type { LiveClock, LiveVisibility } from '@digi/module-ui';

/** How often the device is asked. */
export const CHANGES_MS = 250;
/** A runtime that sends no number is asked this rarely (it may be replaced). */
export const NO_NUMBER_MS = 5000;
/** The audio blocks of a second (`dk_time_blocks`). */
const BLOCKS_PER_SECOND = 1500;
/** A boot time that moved by more than this is another boot (and no drift of the two clocks between two looks). */
const BOOT_MOVED_MS = 2000;

export interface DeviceSample {
  modules: number;
  blocks: number;
}

export interface DeviceChangesDeps {
  /** The number and the clock of the selected target; `null` from a runtime without them. A lost request rejects. */
  read(): Promise<DeviceSample | null>;
  /** The identity of the selected target: another one starts again with nothing compared. */
  target(): unknown;
  /** True while nothing may be asked: no device, or a job (an upload, a flash) has it. Reactive: subscribers hear of a change at once. */
  paused(): boolean;
  clock: LiveClock;
  visibility: LiveVisibility;
  /** Runs once for each change, before `count` moves: the owner of the device reads drops what it has in flight. `booted`: the change is another boot. */
  changed(booted: boolean): void;
}

/** What a module page's channel is told (`ModuleChannelEvent` `live`). */
export interface LiveState {
  paused: boolean;
  changes: number;
}

/** One per app, for its selected target. It asks only while someone watches. */
export function createDeviceChanges(deps: DeviceChangesDeps) {
  const [count, setCount] = createSignal(0);
  let watchers = 0;
  let cancel: (() => void) | undefined;
  let asking = false;
  let last: { target: unknown; modules: number; bootedAt: number } | undefined;

  const bootTime = (sample: DeviceSample) => deps.clock.now() - (sample.blocks * 1000) / BLOCKS_PER_SECOND;

  function take(target: unknown, sample: DeviceSample) {
    const bootedAt = bootTime(sample);
    const before = last?.target === target ? last : undefined;
    last = { target, modules: sample.modules, bootedAt };
    if (!before) return;
    const booted = sample.blocks !== 0 && Math.abs(bootedAt - before.bootedAt) > BOOT_MOVED_MS;
    if (sample.modules === before.modules && !booted) return;
    deps.changed(booted);
    setCount((n) => n + 1);
  }

  async function look(): Promise<number> {
    if (untrack(deps.paused) || !deps.visibility.visible()) return CHANGES_MS;
    const target = deps.target();
    try {
      const sample = await deps.read();
      if (deps.target() !== target) return CHANGES_MS;
      if (!sample) return NO_NUMBER_MS;
      take(target, sample);
    } catch {
      /* a lost request changes nothing */
    }
    return CHANGES_MS;
  }

  function plan(ms: number) {
    if (watchers === 0 || asking || cancel) return;
    cancel = deps.clock.after(ms, () => {
      cancel = undefined;
      asking = true;
      void look().then((next) => {
        asking = false;
        plan(next);
      });
    });
  }

  return {
    /** Moves on each change of the device's module set and each boot seen. */
    count,
    /** Ask while the returned function has not been called. */
    watch(): () => void {
      watchers++;
      plan(CHANGES_MS);
      let done = false;
      return () => {
        if (done) return;
        done = true;
        if (--watchers === 0) {
          cancel?.();
          cancel = undefined;
        }
      };
    },
    /** Call before reading the device: the first number of a target is taken before what is read of it, so no change falls between. */
    async mark(): Promise<void> {
      const target = deps.target();
      if (last?.target === target) return;
      try {
        const sample = await deps.read();
        if (sample && deps.target() === target && last?.target !== target)
          last = { target, modules: sample.modules, bootedAt: bootTime(sample) };
      } catch {
        /* the watch's first look takes it */
      }
    },
    /** The state now, then each change of it, told as it happens. */
    subscribe(listener: (state: LiveState) => void): () => void {
      return createRoot((dispose) => {
        const paused = createMemo(() => deps.paused());
        createComputed(() => {
          const state = { paused: paused(), changes: count() };
          untrack(() => listener(state));
        });
        return dispose;
      });
    },
  };
}

export type DeviceChanges = ReturnType<typeof createDeviceChanges>;
