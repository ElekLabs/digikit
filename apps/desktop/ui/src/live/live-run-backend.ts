// The Workbench's `LiveRun`: the running emulator's sources over the Host, and the names of its code from the address map of the running image
// (our modules) and the FunctionLocator (the firmware index). No UI: a view subscribes to the run and asks it to start and stop.
import type { CodeAddress } from '@digi/dk-session/code-address';
import type { DkProf } from '@digi/dk-session/dkprof';
import type { NameSession } from '@digi/dk-session/log-names';
import type { Host } from '@digi/workbench-core/host/host.ts';
import {
  createCodeNames,
  type CodeNames,
  type CodeNameSources,
  type OurCode,
} from '@digi/workbench-core/live/code-names.ts';
import { createLiveRun, type LiveRun } from '@digi/workbench-core/live/live-run.ts';
import { emulatorLiveSources } from '@digi/workbench-core/live/live-sources.ts';
import type { ProfilerLoan } from '@digi/workbench-core/live/profiler-loan.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import type { FunctionLocator, Resolution } from '../address/function-locator';
import { createEmulatorNames, selectedSymbolImage } from '../log/log-names-backend';

export interface LiveRunBackendDeps {
  host: Host;
  profiler: ProfilerLoan;
  locator: Pick<FunctionLocator, 'resolve'>;
  target: () => TargetBinding;
  /** The number of the emulator's current start; undefined while none is loaded. */
  emulatorStart: () => number | undefined;
  session: () => Promise<NameSession>;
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

async function emulatorCodeNames(deps: LiveRunBackendDeps): Promise<CodeNames> {
  const { host } = deps;
  const release = await selectedSymbolImage(host, deps.target()).catch(() => undefined);
  const names = createEmulatorNames(host, deps.prof);
  try {
    await names.refresh(await deps.session());
  } catch {
    // without the debug module the modules are not named; the firmware's functions are
  }
  const inputs = names.inputs();
  const prof = inputs && (await deps.prof());
  return createCodeNames({
    release: release ?? names.imageHash?.(),
    ours:
      prof &&
      (async (addresses, ret): Promise<(OurCode | undefined)[]> => {
        const { results } = prof.addrLookup({ ...inputs, ret, addrs: addresses.map((addr) => ({ cpu: 'cf', addr })) });
        return results.map((hit) =>
          hit.layer === 'our' && hit.name ? { name: hit.name, module: hit.module ?? undefined } : undefined,
        );
      }),
    functions: host.symbols?.explore?.locate && functionsOf(deps.locator),
  });
}

export function createWorkbenchLiveRun(deps: LiveRunBackendDeps): LiveRun {
  return createLiveRun({
    sources: () => emulatorLiveSources(deps.host.rpc, deps.profiler),
    names: () => emulatorCodeNames(deps),
    subject: () => {
      const start = deps.emulatorStart();
      return deps.target().target.kind === 'emulator' && start !== undefined ? `emulator ${start}` : undefined;
    },
  });
}
