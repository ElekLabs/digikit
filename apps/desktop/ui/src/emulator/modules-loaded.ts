import { bootLoading, poll, type DkSession, type ModuleState, type RuntimeEvents } from '@digi/dk-session';

/**
 * The firmware is ready: the runtime logged FW_READY, after its first UI pass. It needs the debug module's log; a boot without one never gets
 * there, and the caller gives up.
 */
export async function firmwareReady(
  session: Pick<DkSession, 'loadStates'>,
  events: Pick<RuntimeEvents, 'listen' | 'untilFwReady'>,
): Promise<ModuleState[]> {
  await events.listen({ fromBoot: true });
  await events.untilFwReady();
  return session.loadStates();
}

/**
 * The modules of the boot with their load codes, read when the boot report says no module is still loading: the runtime loads the whole selection
 * before its UI loop, and a module with DSP code answers LOADING until it is in. It needs no module (not the debug module's log).
 */
export async function modulesLoaded(session: Pick<DkSession, 'clock' | 'info' | 'loadStates'>): Promise<ModuleState[]> {
  await poll(
    session.clock,
    () => session.info(true),
    (info) => !!info.boot && !bootLoading(info.boot),
    { withinMs: 20_000, intervalMs: 50, retry: true, message: 'the modules of the boot to load' },
  );
  return session.loadStates();
}
