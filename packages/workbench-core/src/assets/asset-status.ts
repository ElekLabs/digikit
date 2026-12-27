// The status of the app's on-demand assets, which `mise run wb` builds in the background in two groups: `app` (patchkit wasm, ports, services, the
// runtime package) and `compiler` (the module toolchain). One owner per app: it asks the host again only while a group is not ready (a failed or missing group
// becomes ready by a later `mise run wb:assets` or `wb:compiler`).
import { createSignal, type Accessor } from 'solid-js';

export type AssetGroup = 'app' | 'compiler';
/** `missing`: not built and no build runs; `mise run wb:compiler` builds it. */
export type GroupStatus = { state: 'ready' | 'building' | 'missing' } | { state: 'failed'; log: string };
export type AssetGroups = Record<AssetGroup, GroupStatus>;

const GROUPS: readonly AssetGroup[] = ['app', 'compiler'];

/** What a user reads of each group. */
export const ASSET_TEXT: Record<AssetGroup, { building: string; failed: string }> = {
  app: { building: 'Preparing the module library…', failed: 'Module library build failed' },
  compiler: { building: 'Building the module compiler…', failed: 'Module compiler build failed' },
};

/** What a host with nothing to build says (the site, the NodeHost). */
export const READY_ASSETS: AssetGroups = { app: { state: 'ready' }, compiler: { state: 'ready' } };

export interface AssetStatus {
  /** The last status read (all ready before the first answer). */
  groups: Accessor<AssetGroups>;
  /** Ask the host now; while a group is not ready, keep asking. A failed read keeps the last status. */
  refresh(): Promise<AssetGroups>;
  /** The group's status once it is not building. */
  settled(group: AssetGroup): Promise<GroupStatus>;
  /** `f` runs each time the group becomes ready. */
  onReady(group: AssetGroup, f: () => void): void;
  dispose(): void;
}

export function createAssetStatus(
  read: () => Promise<AssetGroups>,
  sleep: () => Promise<void> = () => new Promise((r) => setTimeout(r, 1000)),
): AssetStatus {
  const [groups, setGroups] = createSignal<AssetGroups>(READY_ASSETS);
  const ready = new Set<{ group: AssetGroup; f: () => void }>();
  const waiting = new Set<{ group: AssetGroup; go: (status: GroupStatus) => void }>();
  let polling = false;
  let disposed = false;
  const pending = () => GROUPS.some((g) => groups()[g].state !== 'ready');

  const publish = (next: AssetGroups): void => {
    const last = groups();
    if (GROUPS.every((g) => last[g].state === next[g].state)) return;
    setGroups(next);
    for (const l of ready) if (last[l.group].state !== 'ready' && next[l.group].state === 'ready') l.f();
    for (const w of waiting) {
      if (next[w.group].state === 'building') continue;
      waiting.delete(w);
      w.go(next[w.group]);
    }
  };

  const ask = async (): Promise<void> => {
    try {
      const next = await read();
      if (!disposed) publish(next);
    } catch {
      // the last status stands
    }
  };

  const poll = async (): Promise<void> => {
    if (polling) return;
    polling = true;
    while (!disposed && pending()) {
      await sleep();
      await ask(); // a disposed owner publishes nothing
    }
    polling = false;
  };

  return {
    groups,
    async refresh() {
      await ask();
      void poll();
      return groups();
    },
    settled(group) {
      const now = groups()[group];
      if (now.state !== 'building') return Promise.resolve(now);
      return new Promise((go) => waiting.add({ group, go }));
    },
    onReady(group, f) {
      ready.add({ group, f });
    },
    dispose() {
      disposed = true;
    },
  };
}
