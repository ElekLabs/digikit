// The Workbench's `LiveRun`: the running emulator's sources over the Host, and the names of its code from the address map of the running image
// (our modules) and the FunctionLocator (the firmware index). No UI: a view subscribes to the run and asks it to start and stop.
import type { CodeAddress } from '@digi/dk-session/code-address';
import type { DkProf } from '@digi/dk-session/dkprof';
import { samplerClient } from '@digi/dk-session/sampler';
import type { Host } from '@digi/workbench-core/host/host.ts';
import { createCodeNames, type CodeNames, type CodeNameSources } from '@digi/workbench-core/live/code-names.ts';
import { createLiveRun, type LiveRun } from '@digi/workbench-core/live/live-run.ts';
import { liveSources } from '@digi/workbench-core/live/live-sources.ts';
import { createModuleNames } from '@digi/workbench-core/live/module-names.ts';
import type { ProfilerLoan } from '@digi/workbench-core/live/profiler-loan.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import type { FunctionLocator, Resolution } from '../address/function-locator';
import { selectedSymbolImage } from '../log/log-names-backend';

export interface LiveRunBackendDeps {
  host: Host;
  profiler: ProfilerLoan;
  locator: Pick<FunctionLocator, 'resolve'>;
  target: () => TargetBinding;
  /** The number of the emulator's current start; undefined while none is loaded. */
  emulatorStart: () => number | undefined;
  prof: () => Promise<DkProf>;
}

/** Where one address stands once the locator has answered. */
const located = (locator: Pick<FunctionLocator, 'resolve'>, code: CodeAddress) =>
  new Promise<Resolution>((done) => locator.resolve(code, (at) => at.state !== 'asking' && done(at)));

function functionsOf(locator: Pick<FunctionLocator, 'resolve'>): CodeNameSources['functions'] {
  return async (release, addresses, ret) => {
    // asked in one turn, so the locator asks the index once
    const answers = await Promise.all(addresses.map((addr) => located(locator, { cpu: 'cf', addr, release, ret })));
    return answers.map((answer) => {
      // without an answer a function that ran would read as one that did not
      if (answer.state === 'no-database') throw new Error('This firmware release has no function database.');
      if (answer.state === 'not-asked') throw new Error('The firmware index did not answer.');
      return answer.state === 'found' ? answer.at.function : undefined;
    });
  };
}

/** The names of the running image's code. Those of our own modules are read through the emulator's controller: a device has none yet. */
async function codeNames(deps: LiveRunBackendDeps, onEmulator: boolean): Promise<CodeNames> {
  const { host } = deps;
  return createCodeNames({
    release: await selectedSymbolImage(host, deps.target()).catch(() => undefined),
    ours: onEmulator
      ? createModuleNames({
          rpc: host.rpc,
          prof: deps.prof,
          moduleMaps: async (device) => (await host.library.readMaps(device)).modules.map((m) => m.json),
        })
      : undefined,
    functions: host.symbols?.explore?.locate && functionsOf(deps.locator),
  });
}

/** Every target is measured by the sampler of its debug module; an emulator is also seen from outside. */
export function createWorkbenchLiveRun(deps: LiveRunBackendDeps): LiveRun {
  const onEmulator = () => deps.target().target.kind === 'emulator';
  return createLiveRun({
    sources: async () =>
      liveSources({
        sampler: async () => samplerClient(await deps.target().session()),
        emulator: onEmulator() ? { rpc: deps.host.rpc, profiler: deps.profiler } : undefined,
      }),
    names: () => codeNames(deps, onEmulator()),
    subject: () => {
      const { kind } = deps.target().target;
      if (kind === 'none') return undefined;
      if (!onEmulator()) return kind;
      const start = deps.emulatorStart();
      return start === undefined ? undefined : `${kind} ${start}`;
    },
  });
}
