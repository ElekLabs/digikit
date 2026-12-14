import { createEffect, createMemo, createSignal, onCleanup, untrack } from 'solid-js';
import {
  describeSafeBoot,
  faultSummary,
  loadResultText,
  readFault,
  type DkBootReport,
  type DkInfoFull,
} from '@digi/dk-session';
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import { targetKey } from '@digi/workbench-core/transfer/session-core.ts';
import { targetLabel, type TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import type { LogInput } from '@digi/workbench-core/log/log-entry.ts';
import { windowShown } from '../log/log-follow-core.ts';

const LOADING = 1; // The boot result for a module whose DSP part is still loading.

function safeMessage(info: DkInfoFull): string | undefined {
  return describeSafeBoot(info)?.summary;
}

function reportDetail(boot: DkBootReport | undefined): string {
  if (!boot) return 'INFO: safe_mode=true, boot report unavailable';
  const failed = [...new Set(boot.results.filter((r) => r < 0))].map((r) => `${r}: ${loadResultText(r)}`);
  return [
    `sequence=${boot.sequence}, counter=${boot.counter}, reason=${boot.reason}, coreCause=${boot.coreCause}`,
    `stable=${boot.stable}, selected=${boot.selected}, loaded=${boot.loaded}, results=[${boot.results.join(', ')}]`,
    ...failed.map((f) => `result ${f}`),
  ].join('\n');
}

interface BootMonitorOptions {
  binding(): TargetBinding;
  enabled(): boolean;
  /** Local emulator boot generation. MIDI targets use the INFO fields alone. */
  generation(): number;
  push(inputs: LogInput[]): void;
  shown?(): boolean;
}

/** Observe boots of the selected target over its shared session, independently of Log Follow. */
export function createBootMonitor(options: BootMonitorOptions) {
  const selected = createMemo(options.binding);
  const enabled = createMemo(options.enabled);
  const generation = createMemo(() => (selected().target.kind === 'emulator' ? options.generation() : undefined));
  const scope = createMemo(() => {
    const source = selected();
    const bootGeneration = generation();
    const [message, setMessage] = createSignal<string>();
    return { source, bootGeneration, message, setMessage };
  });
  const shown = options.shown ?? windowShown;
  const observed = new Map<string, string>();

  createEffect(() => {
    const initialScope = scope();
    const { source, bootGeneration, setMessage } = initialScope;
    if (!enabled() || source.target.kind === 'none') return;
    const emulator = source.target.kind === 'emulator';
    const origin = emulator ? 'emulator' : 'device';
    const key = targetKey(source.target);
    const label = targetLabel(source.target);
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const check = () => {
      if (stopped) throw new Error('Boot observation ended');
      source.check();
    };
    onCleanup(() => {
      stopped = true;
      clearTimeout(timer);
    });

    const poll = async () => {
      try {
        if (!shown()) return;
        check();
        const session = await source.session();
        if (!shown()) return;
        check();
        const info = await session.info(true);
        check();
        const boot = info.boot;
        const safe = safeMessage(info);
        setMessage(safe);
        // The counter and reason describe the start of this boot. Stability and load results can change within it.
        const identity = JSON.stringify([
          bootGeneration,
          info.image_id,
          info.runtime,
          boot ? [boot.sequence, boot.counter, boot.reason, boot.coreCause] : info.safe_mode,
        ]);
        if (observed.get(key) === identity) return;
        if (!safe && boot?.results.includes(LOADING)) return;
        const failures = boot?.results.filter((result) => result < 0).length ?? 0;
        const loadSummary =
          boot && `${boot.loaded}/${boot.selected} modules loaded${failures ? `, ${failures} failed` : ''}`;
        const summary = safe ?? loadSummary;
        if (!summary) {
          observed.set(key, identity);
          return;
        }
        let detail = reportDetail(boot);
        const expectedFault =
          boot?.reason === BOOT_LEVEL.SAFE_DSP ? 'dsp' : boot?.reason === BOOT_LEVEL.SAFE_PANIC ? 'panic' : undefined;
        if ((info.fault_found || safe) && shown()) {
          try {
            const fault = await readFault({
              request: (cmd, body) => {
                check();
                return session.request(cmd, body, true);
              },
            });
            if (fault && (!expectedFault || fault.kind === expectedFault))
              detail += `\nLast saved fault: ${faultSummary(fault)} (raw: 0x${fault.at.toString(16).padStart(8, '0')})`;
          } catch {
            // The reported boot is still useful when the optional settings read fails.
          }
        }
        check();
        observed.set(key, identity);
        options.push([
          {
            source: origin,
            level: safe || failures ? 'error' : 'info',
            text: `${label} boot: ${summary}`,
            detail,
            rt: { origin, module: '' },
          },
        ]);
      } catch {
        // Keep the last warning for this target through a transient link failure.
      } finally {
        if (!stopped) timer = setTimeout(() => void poll(), emulator ? 2000 : 5000);
      }
    };
    untrack(() => void poll());
  });

  return () => scope().message();
}
