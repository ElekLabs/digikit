import type { DkSession, ModuleState, RuntimeEvents } from '@digi/dk-session';

/**
 * The modules of the boot with their load codes, read when the runtime says its boot is through: the modules are loaded before the first UI pass
 * (the FW_READY event), so that event is the moment to ask. It needs the debug module's log; a boot without one never gets there, and the caller
 * gives up.
 */
export async function modulesLoaded(
  session: Pick<DkSession, 'loadStates'>,
  events: Pick<RuntimeEvents, 'listen' | 'untilFwReady'>,
): Promise<ModuleState[]> {
  await events.listen({ fromBoot: true });
  await events.untilFwReady();
  return session.loadStates();
}
