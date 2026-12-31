// The owner of the modules that the DSP page offers: the rig's list, read each time the page opens.
import { createMemo, createResource } from 'solid-js';
import { errorText } from '@digi/error-text';
import type { Host } from '@digi/workbench-core/host/host.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';

export interface ModuleOption {
  id: string;
  /** Not in the module library. */
  unavailable?: boolean;
}

export function createModuleList(
  /** The host's rig; undefined while the page is not shown. */
  rig: () => Host['dspQuality'] | undefined,
  /** Modules that stay offered when the list does not have them: the chosen one and the workspace's. */
  kept: () => (string | undefined)[],
) {
  const [catalog] = createResource(rig, async (port) => {
    try {
      return { modules: await port.listModules() };
    } catch (cause) {
      return { error: `Modules did not load. ${errorText(cause)}` };
    }
  });
  // a resource read while it loads replaces the page area with "Loading…": read it only once it has a value
  const listed = () => settled(catalog)?.modules;
  const has = (id: string) => !!listed()?.some((module) => module.id === id);
  const options = createMemo<ModuleOption[]>(() => {
    const known = listed();
    const others = [...new Set(kept())]
      .filter((id): id is string => !!id && !has(id))
      .map((id) => ({ id, unavailable: !!known }));
    return [...others, ...(known ?? []).map(({ id }) => ({ id }))];
  });
  return {
    options,
    loading: () => !!rig() && catalog.loading,
    error: () => (catalog.loading ? undefined : settled(catalog)?.error),
    /** The list is read and has no module. */
    empty: () => listed()?.length === 0,
    /** The list is read and has modules. */
    some: () => !!listed()?.length,
    /** The list is read and does not have this module: no run can start. */
    refuses: (module: string) => !!module && !!listed() && !has(module),
  };
}
