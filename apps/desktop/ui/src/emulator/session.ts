import { createSignal, onCleanup } from 'solid-js';
import type { EmuLaunch, Host } from '@digi/workbench-core/host/host.ts';
import type { EmulatorRuntime, RuntimeUpdate } from '@digi/workbench-core/runtime/runtime.ts';
import { createNativeRuntime } from '../native/native-runtime';
import type { BuildInfo } from './pgo-warning';
import { errorText } from '@digi/error-text';

type SessionOptions = {
  host: Pick<Host, 'emu' | 'rpc'>;
  update: (update: RuntimeUpdate) => void;
  pollAudio: () => Promise<void>;
  pollHealth: () => Promise<void>;
};

/** What the session calls once it runs: the app's start and the source watcher's tick. They belong to the workspace, made after the session. */
export interface SessionHandlers {
  applyLaunch: (launch: EmuLaunch) => Promise<void>;
  pollSource: () => Promise<void>;
}

export type SessionRuntime = Omit<EmulatorRuntime, 'stop' | 'dispose'>;

/** Under the Workbench window's Solid owner, keep the native runtime and its reads alive across page changes. */
export function createEmulatorSession(options: SessionOptions) {
  const [runtime, setRuntime] = createSignal<EmulatorRuntime>();
  const [outsideApp, setOutsideApp] = createSignal(false);
  const [buildInfo, setBuildInfo] = createSignal<BuildInfo>();
  const lifetime = new AbortController();
  const { signal } = lifetime;
  const timers: ReturnType<typeof setInterval>[] = [];

  const update = (event: RuntimeUpdate) => {
    if (!signal.aborted) options.update(event);
  };
  const applyLaunch = async (handlers: SessionHandlers) => {
    try {
      const launch = await options.host.emu.launch();
      if (!signal.aborted) await handlers.applyLaunch(launch);
    } catch (error) {
      update({ type: 'error', error: errorText(error) });
    }
  };
  const start = async (handlers: SessionHandlers) => {
    const r = await createNativeRuntime(options.host, update, signal);
    if (signal.aborted) {
      r?.dispose();
      return;
    }
    if (!r) {
      setOutsideApp(true);
      return;
    }
    setRuntime(r);
    if (signal.aborted) return;
    void options.host.emu.buildInfo<BuildInfo>().then(
      (info) => {
        if (!signal.aborted) setBuildInfo(info);
      },
      () => {
        if (!signal.aborted) setBuildInfo(undefined);
      },
    );
    void applyLaunch(handlers);
    timers.push(globalThis.setInterval(() => void handlers.pollSource(), 1000));
    timers.push(globalThis.setInterval(() => void options.pollAudio(), 1000));
    timers.push(globalThis.setInterval(() => void options.pollHealth(), 1000));
  };

  onCleanup(() => {
    lifetime.abort();
    timers.forEach((t) => globalThis.clearInterval(t));
    const r = runtime();
    setRuntime(undefined);
    r?.dispose();
  });

  return {
    /** Start the native runtime and the polls, once the handlers exist (under the window's `onMount`). */
    start,
    runtime: (): SessionRuntime | undefined => runtime(),
    stopSession: async () => runtime()?.stop(),
    outsideApp,
    buildInfo,
    signal,
  };
}
