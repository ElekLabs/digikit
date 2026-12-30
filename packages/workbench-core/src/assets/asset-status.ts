// The status of the app's on-demand assets, which `mise run wb` builds in the background in two groups: `app` (patchkit wasm, ports, services, the
// runtime package) and `compiler` (the module toolchain). One owner per app: it asks the host again only while a group is not ready (a failed or missing group
// becomes ready by a later `mise run wb:assets` or `wb:compiler`).
import { createSignal, type Accessor } from 'solid-js';

export type AssetGroup = 'app' | 'compiler';
/** `missing`: not built and no build runs; `mise run wb:compiler` builds it. */
export type GroupStatus = { state: 'ready' | 'building' | 'missing' } | { state: 'failed'; log: string };
export type AssetGroups = Record<AssetGroup, GroupStatus>;

const GROUPS: readonly AssetGroup[] = ['app', 'compiler'];

/** What a user reads of each group; `build`: the command that builds a missing one. */
export const ASSET_TEXT: Record<
  AssetGroup,
  { name: string; building: string; failed: string; missing: string; build: string }
> = {
  app: {
    name: 'Module library',
    building: 'Preparing the module library…',
    failed: 'Module library build failed',
    missing: 'Module library not built',
    build: 'mise run wb:assets',
  },
  compiler: {
    name: 'Module compiler',
    building: 'Building the module compiler…',
    failed: 'Module compiler build failed',
    missing: 'Module compiler not built',
    build: 'mise run wb:compiler',
  },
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
  /** `f` runs each time a group's state changes. */
  onChange(f: (group: AssetGroup, next: GroupStatus, last: GroupStatus) => void): void;
  /** `f` runs each time the group becomes ready. */
  onReady(group: AssetGroup, f: () => void): void;
  dispose(): void;
}

export function createAssetStatus(
  read: () => Promise<AssetGroups>,
  sleep: () => Promise<void> = () => new Promise((r) => setTimeout(r, 1000)),
): AssetStatus {
  const [groups, setGroups] = createSignal<AssetGroups>(READY_ASSETS);
  const changes = new Set<(group: AssetGroup, next: GroupStatus, last: GroupStatus) => void>();
  const waiting = new Set<{ group: AssetGroup; go: (status: GroupStatus) => void }>();
  let polling = false;
  let disposed = false;
  const pending = () => GROUPS.some((g) => groups()[g].state !== 'ready');

  const publish = (next: AssetGroups): void => {
    const last = groups();
    if (GROUPS.every((g) => last[g].state === next[g].state)) return;
    setGroups(next);
    for (const group of GROUPS)
      if (last[group].state !== next[group].state) for (const f of changes) f(group, next[group], last[group]);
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
    onChange(f) {
      changes.add(f);
    },
    onReady(group, f) {
      changes.add((changed, next) => {
        if (changed === group && next.state === 'ready') f();
      });
    },
    dispose() {
      disposed = true;
    },
  };
}
