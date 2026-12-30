import type { DspMode } from '../src/session-policy.ts';
import type { DevEmu, DevReloadReport, ModuleChannel } from '../src/dev/emu.ts';
import type { Clock } from '../src/emulated-clock.ts';

/** A clock that moves only when something pauses on it. */
export function fakeClock(): Clock & { at: number } {
  const clock = {
    at: 0,
    now: async () => clock.at,
    pause: async (ms: number) => {
      clock.at += ms;
    },
    describe: async () => 'fake',
  };
  return clock;
}

export interface FakeEmu extends DevEmu {
  calls: string[];
  /** The next replies of `dev.reload` (the last one repeats); an Error is thrown. */
  reloads: (DevReloadReport | Error)[];
  /** What `modules.reload` answers. */
  moduleResult:
    | { reloaded?: string[]; refused?: { path: string; result: number }[]; failed?: { path: string; result: number }[] }
    | undefined;
  frames: Uint8Array[];
  stackNow: { view: number; vptr: number; opaque: number }[];
  /** The menu on top: a DOWN tap selects the next row (stopping at the last), unless `menuStuck` (a dropped key, or no menu on top). */
  menuRows: number;
  menuSelected: number;
  menuStuck: boolean;
}

/** A running emulator that records what the loop asks of it. */
export function fakeEmu(over: { dsp?: DspMode; status?: { dsp?: string; audio?: unknown } } = {}): FakeEmu {
  const dsp = over.dsp ?? 'zero';
  const calls: string[] = [];
  const clock = fakeClock();
  let reloadAt = 0;
  const emu: FakeEmu = {
    calls,
    reloads: [{ path: 'none' }],
    moduleResult: undefined,
    frames: [new Uint8Array(1024)],
    stackNow: [{ view: 1, vptr: 2, opaque: 1 }],
    menuRows: 12,
    menuSelected: 0,
    menuStuck: false,
    device: 'dn2',
    dsp,
    runDir: '/run',
    // a runtime with the debug module and a quiet log
    log: {
      info: async () => ({ log_sink: true, safe_mode: false }) as never,
      logPage: async () => [0, 0, []],
    },
    clock,
    status: async () => over.status ?? { dsp, audio: dsp === 'sharc' ? {} : null },
    stack: async () => emu.stackNow,
    menu: async () => ({ items: emu.menuRows, selected: emu.menuSelected }),
    frame: async () => emu.frames[Math.min((clock.at / 60) | 0, emu.frames.length - 1)]!,
    ui: {
      tap: async (key, o) => {
        if (key === 'DOWN' && !emu.menuStuck) emu.menuSelected = Math.min(emu.menuSelected + 1, emu.menuRows - 1);
        calls.push(
          `tap ${String(key)}${o.held !== undefined ? ` held ${String(o.held)}` : ''} until ${Object.keys(o.until)[0]}`,
        );
      },
      hold: async (key, down, until) => {
        calls.push(`${down ? 'down' : 'up'} ${String(key)} until ${Object.keys(until)[0]}`);
      },
      turn: async (enc, by, o) => {
        calls.push(`turn ${String(enc)} ${by} until ${Object.keys(o.until)[0]}`);
      },
      wait: async (until) => {
        calls.push(`wait ${JSON.stringify(until)}`);
      },
    },
    waitEvent: async (kind, within) => {
      calls.push(`event ${kind} ${within}`);
    },
    async devReload() {
      calls.push('dev.reload');
      const next = emu.reloads[Math.min(reloadAt++, emu.reloads.length - 1)]!;
      if (next instanceof Error) throw next;
      return next;
    },
    modules: {
      put: async (path, bytes) => {
        calls.push(`put ${path} ${bytes.length}`);
      },
      reload: async (paths) => {
        calls.push(`reload ${paths.join(',')}`);
        return { reloaded: paths, refused: [], failed: [], ...emu.moduleResult };
      },
    } satisfies ModuleChannel,
    arena: async () => null,
    detach: async () => {
      calls.push('detach');
    },
    stop: async () => {
      calls.push('stop');
    },
  };
  return emu;
}
