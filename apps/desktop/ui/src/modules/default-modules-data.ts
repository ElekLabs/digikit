/// <reference types="vite/client" />
// The data side of the desktop's default modules: the edition's list (edition/edition.ts) with the one-line summary of each
// module's own module.toml, and the manifests' device filter and the wait for the runtime. The install itself is in default-modules.ts. Host tests: apps/desktop/ui/tests/modules/default-modules.test.ts.
import { parse } from 'smol-toml';
import { DkError, type DkSession } from '@digi/dk-session';
import type { Edition, SupportsDevice } from '@digi/workbench-core/edition/edition.ts';
import { manifestDevices } from '@digi/workbench-core/library/manifest.ts';
import type { DefaultModuleEntry } from '@digi/workbench-core/firmware/default-modules-core.ts';
import { errorText } from '@digi/error-text';

// the one-line summary of a module is in its own module.toml
const manifests = import.meta.glob('../../../../../modules/*/*/*/module.toml', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

/** The `summary` of the module with this id in a set of module.toml texts, or ''. */
export function summaryOf(texts: string[], id: string): string {
  return moduleInfo(texts, id)?.summary ?? '';
}

/** Whether the module of this id in a set of module.toml texts runs on the device; a module with no ports runs on any, a module the texts lack is left to the install to refuse. */
export function supportsIn(texts: string[], id: string, device: string): boolean {
  const info = moduleInfo(texts, id);
  return !info || info.devices.length === 0 || info.devices.includes(device);
}

function moduleInfo(texts: string[], id: string): { summary: string; devices: string[] } | undefined {
  for (const text of texts) {
    const m = (parse(text) as { module?: { id?: string; summary?: string; ports?: string[] } }).module;
    if (m?.id === id) return { summary: m.summary ?? '', devices: manifestDevices({ ports: m.ports ?? [] }) };
  }
  return undefined;
}

/** The module manifests of the repository, for the edition's device filter. */
export const supportsDevice: SupportsDevice = (id, device) => supportsIn(Object.values(manifests), id, device);

/** The list for a device id: the edition's default modules, each with its one-line summary (a module the repository does not know has none; the install says that it has no .dkm). */
export function entries(edition: Edition, device: string): DefaultModuleEntry[] {
  return edition.defaultModules(device).map((id) => ({ id, summary: summaryOf(Object.values(manifests), id) }));
}

/** Ask INFO until the runtime answers (a booting emulator or a device that just flashed does not yet). */
export async function waitForRuntime(
  s: Pick<DkSession, 'info'>,
  limits = { ms: 60_000, everyMs: 1000 },
  sleep: (ms: number) => Promise<void> = (ms) => new Promise((r) => setTimeout(r, ms)),
  now: () => number = Date.now,
): Promise<void> {
  const end = now() + limits.ms;
  let last = 'no answer';
  for (;;) {
    try {
      const info = await s.info(true);
      if (info.runtime >= 4) return;
      last = 'the firmware answers but has no digikit runtime';
    } catch (e) {
      if (e instanceof DkError && e.kind === 'cancelled') throw e;
      last = errorText(e);
    }
    if (now() >= end)
      throw new Error(`the runtime does not answer INFO within ${Math.round(limits.ms / 1000)} s (${last})`);
    await sleep(limits.everyMs);
  }
}
