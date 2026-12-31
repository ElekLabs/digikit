import { createEffect, createMemo, createSignal, onCleanup, untrack } from 'solid-js';
import {
  bootLoading,
  describeSafeBoot,
  faultSummary,
  fmtVersion,
  loadResultText,
  moduleReason,
  readFault,
  stateModule,
  type DkBootReport,
  type CodeAddress,
  savedAddresses,
  type DkInfoFull,
  type ModuleState,
} from '@digi/dk-session';
import { deviceRuntime } from '@digi/workbench-core/modules/device-runtime.ts';
import type { BootFailure } from '@digi/workbench-core/modules/stale-modules.ts';
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import { targetKey } from '@digi/workbench-core/transfer/session-core.ts';
import { targetLabel, type TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import type { LogInput } from '@digi/workbench-core/log/log-entry.ts';
import { windowShown } from '../log/log-follow-core.ts';
import {
  cardRecord,
  crashedWhileWatched,
  NOT_WATCHING,
  observe,
  watchSubject,
  type CrashWatch,
} from '../log/crash-watch.ts';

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

const modules = (n: number) => `${n} module${n === 1 ? '' : 's'}`;

/** Why the stale files were refused, when every file gives the same version and it is not the device's; else undefined. */
function staleText(failed: BootFailure[], device: number): string | undefined {
  const lead = failed.length === 1 ? 'It was' : 'They were';
  const built = new Set(failed.map((f) => (f.built === undefined ? undefined : f.built & 0x7fffffff)));
  const [version] = built;
  const own = device & 0x7fffffff;
  if (built.size !== 1 || version === undefined || version === own) return undefined;
  const age = version < own ? 'an older' : 'a newer';
  return `${lead} built for ${age} runtime (${fmtVersion(version)}, this one is ${fmtVersion(own)})`;
}

function failureLine(
  count: number,
  failed: BootFailure[] | undefined,
  states: ModuleState[],
  device: number | null,
): string {
  const head = `${modules(count)} didn't load`;
  if (!failed?.length) return `${head}, and the reason couldn't be read`;
  const allStale = failed.every((f) => f.stale);
  const why = allStale && device !== null ? staleText(failed, device) : undefined;
  if (why) return `${head}: ${failed.map((f) => f.label).join(', ')}. ${why}.`;
  const reason = (f: BootFailure) => {
    const state = states.find((s) => stateModule(s) === f.label);
    const words = f.built === undefined || device === null ? undefined : { built: f.built, device };
    return (state && moduleReason(state, words)) ?? f.reason;
  };
  const each = failed.map(
    (f) => `${f.label}: ${allStale ? reason(f) : f.stale ? 'built for another runtime' : f.reason}`,
  );
  return `${head}: ${each.join('; ')}`;
}

interface BootMonitorOptions {
  /** The stock hash of the firmware the target runs, for the address of a crash. */
  release?(source: TargetBinding): Promise<string | undefined>;
  binding(): TargetBinding;
  enabled(): boolean;
  /** Local emulator boot generation. MIDI targets use the INFO fields alone. */
  generation(): number;
  push(inputs: LogInput[]): void;
  /** The failed modules among the boot's load states, by name and reason. */
  failures(states: ModuleState[]): Promise<BootFailure[]>;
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
  const watches = new Map<string, CrashWatch>();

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
        if (!safe && boot && bootLoading(boot)) return;
        const failures = boot?.results.filter((result) => result < 0).length ?? 0;
        if (!safe && !boot) {
          observed.set(key, identity);
          return;
        }
        let failed: BootFailure[] | undefined;
        let states: ModuleState[] = [];
        if (!safe && failures) {
          try {
            check();
            states = await session.loadStates();
            failed = await options.failures(states);
          } catch {
            // The line says that the reason could not be read.
          }
        }
        const text = safe
          ? `${label} boot: ${safe}`
          : failures
            ? failureLine(failures, failed, states, deviceRuntime(info).version)
            : `${modules(boot!.loaded)} loaded`;
        let detail = reportDetail(boot);
        let addresses: CodeAddress[] | undefined;
        const expectedFault =
          boot?.reason === BOOT_LEVEL.SAFE_DSP ? 'dsp' : boot?.reason === BOOT_LEVEL.SAFE_PANIC ? 'panic' : undefined;
        const subject = watchSubject(info.image_id, bootGeneration);
        let watch = watches.get(key) ?? NOT_WATCHING;
        const reported = !!(info.fault_found || safe);
        // also read where the watch is to begin: what is on the card then is from before it
        const begins = !!subject && !(watch.state === 'watching' && watch.subject === subject);
        if ((reported || begins) && shown()) {
          try {
            const fault = await readFault({
              request: (cmd, body) => {
                check();
                return session.request(cmd, body, true);
              },
            });
            watch = observe(watch, subject, fault ? [cardRecord(fault)] : []);
            watches.set(key, watch);
            if (reported && fault && (!expectedFault || fault.kind === expectedFault)) {
              detail += `\nLast saved fault: ${faultSummary(fault)} (raw: 0x${fault.at.toString(16).padStart(8, '0')})`;
              // only a CPU crash keeps an address
              if (fault.kind === 'cpu') {
                const address: CodeAddress = { label: 'pc', cpu: 'cf', addr: fault.at };
                const release = crashedWhileWatched(watch, subject, cardRecord(fault))
                  ? await options.release?.(source).catch(() => undefined)
                  : undefined;
                addresses = release ? [{ ...address, release }] : savedAddresses([address]);
              }
            }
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
            text,
            detail,
            ...(addresses ? { addresses } : {}),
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
