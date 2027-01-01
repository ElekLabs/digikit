import fs from 'node:fs';
import { fileHashHex, poll, RUNTIME_SERVICE_NAMES, RuntimeEvents, type DkSession } from '@digi/dk-session';
import { libraryModuleOf, nodeHeaderReader, type Device } from '@digi/test-support';
import { type Session } from '@digi/test-support/device';
import { install } from '@digi/workbench-core/modules/install.ts';
import { conflictText } from '@digi/workbench-core/card/placement.ts';
import { nameHash, portFileOf, serviceFileOf } from '@digi/workbench-core/modules/services.ts';
import type { InstallDeps } from '@digi/workbench-core/modules/transfer-types.ts';
import { timePhase } from '../timing.ts';
import { DEBUG_MODULE } from './debug-module.ts';
import { moduleArtifact } from './module-artifact.ts';
import { neededServices, cardPortFile, requireCoupledForServices, servicePath } from './service-files.ts';

/** Emulated milliseconds the boot-time loads of the installed modules may take after the boot is seen. */
const MODULES_LOADED_EMULATED_MS = 30_000;

/**
 * The services the modules need, as the workbench engine takes them: each bound for the stock firmware (the Nx target `<service id>:bind`) and the port file of the
 * device's firmware. The engine puts on the card the ones the modules' NEEDS name (`install`); a service with a DSP part needs a session that runs the coupled mode.
 */
async function serviceDeps(
  device: Device,
  artifacts: string[],
  session: Pick<Session, 'status'> | undefined,
): Promise<InstallDeps> {
  const reader = nodeHeaderReader();
  const needed = neededServices(artifacts).map((s) => ({ name: s.service, file: moduleArtifact(device, s.moduleId) }));
  // the rule holds whenever a service goes on the card: a call without a session cannot show the mode, so it is refused for a service with a DSP part
  requireCoupledForServices(
    needed.map((s) => ({ name: servicePath(s.name), file: s.file })),
    session ? (await session.status()).dsp : undefined,
  );
  const services = needed.map(({ name, file }) => {
    const bytes = new Uint8Array(fs.readFileSync(file));
    const service = serviceFileOf(reader, name, bytes, fileHashHex(bytes));
    if (!service) throw new Error(`${file} is not a service file with a PROVIDES item`);
    return service;
  });
  // the port file the services resolve their firmware names from: only a card that holds a service holds it (the record declares it with a service)
  const ports = [];
  if (services.length) {
    const port = cardPortFile(device);
    const portBytes = new Uint8Array(fs.readFileSync(port.file));
    const portFile = portFileOf(
      reader,
      port.name.replace(/^ports\/|\.dkport$/g, ''),
      portBytes,
      fileHashHex(portBytes),
    );
    if (!portFile) throw new Error(`${port.file} is not a port file`);
    ports.push(portFile);
  }
  return {
    services,
    ports,
    runtimeIdentity: (info) => ({ version: info.runtime, fingerprint: info.svc_abi, fw: info.fw_id }),
    runtimeServices: new Set(RUNTIME_SERVICE_NAMES.map(nameHash)),
  };
}

/**
 * Upload of prepared modules through the workbench engine (`install`: skips unchanged hashes, verifies each file), then one selection with all of them (in this order),
 * one restart, then wait for their registration. With `device`, the services that the modules need go on the card too (`serviceDeps`; the runtime finds them by name at
 * boot); a module the engine refuses (a service it needs is missing, or the port file does not fit) throws here. With the debug module in the list, `dk.waitForBoot()` ends on the
 * log's FW_READY: the boot intro is over and the stock MidiRpc service answers (without the log, the session's own probe before the first stock request covers it).
 */
export async function installModules(
  dk: DkSession,
  modules: { id: string; artifact: string }[],
  { device, session }: { device?: Device; session?: Pick<Session, 'status' | 'client'> } = {},
): Promise<void> {
  await timePhase(
    'module.install',
    async () => {
      const reader = nodeHeaderReader();
      const library = await Promise.all(modules.map((m) => libraryModuleOf(reader, m.id, m.artifact)));
      const deps = device
        ? await serviceDeps(
            device,
            modules.map((m) => m.artifact),
            session,
          )
        : undefined;
      const refusals: string[] = [];
      await timePhase('module.upload', async () => {
        const { conflicts } = await install(
          dk,
          reader,
          library.map((m) => m.id),
          library,
          (e) => {
            if (e.event === 'refuse' && e.refusal) refusals.push(JSON.stringify(e.refusal));
          },
          // a fresh card of a test: no update keeps files on it
          deps && { ...deps, mayReplace: async () => true },
        );
        if (conflicts) throw new Error(conflictText(conflicts));
      });
      if (refusals.length) throw new Error(`the install refused ${refusals.join('; ')}`);
      const paths = library.map((m) => m.path);
      await dk.select(paths);
      await timePhase('protocol.restart', () => dk.restart());
      // waitForBoot ends at FW_READY with the debug module (the log), after the stock MidiRpc service answers
      await timePhase('protocol.waitForBoot', () => dk.waitForBoot());
      const want = modules.map((m) => m.id);
      if (want.includes(DEBUG_MODULE)) {
        // the debug module's log is there: the runtime's own events say when each module of the selection is in (MOD_LOAD, and MOD_DSP for a DSP part), no list poll
        const events = new RuntimeEvents(dk, dk.clock);
        await events.listen({ fromBoot: true });
        // a DSP part completes (MOD_DSP) only when the session runs the SHARC DSP: without it the CF part (MOD_LOAD) is final
        const dsp = session ? (await session.status()).dsp === 'sharc' : true;
        await events.untilModulesActive(modules.length, { withinMs: MODULES_LOADED_EMULATED_MS * 4, dsp });
        return;
      }
      const loaded = async () => (await dk.modules()).map((entry) => entry.name);
      // the module loads (DSP parts take many blocks) run on the session's clock: emulated time on the harness, wall time on a bare DkSession
      await poll(dk.clock, loaded, (names) => want.every((id) => names.includes(id)), {
        withinMs: MODULES_LOADED_EMULATED_MS,
        intervalMs: 500,
        message: `modules ${want.join(' ')} not listed`,
        retry: true,
      });
    },
    { detail: modules.map((m) => m.id).join(' ') },
  );
}

/** One prepared module alone (a test that does not read the log). Pass `device` to put the services it needs on the card. */
export function installModule(
  dk: DkSession,
  id: string,
  artifact: string,
  options?: { device?: Device; session?: Pick<Session, 'status' | 'client'> },
): Promise<void> {
  return installModules(dk, [{ id, artifact }], options);
}
