// What is open on the Explore tab. It lives as long as the Firmware page, so another tab or page does not lose it.
import { createMemo, createResource, createSignal } from 'solid-js';
import type { FirmwareCpu, FirmwareExploreHost } from '@digi/workbench-core/host/firmware-index.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';

export type ExploreItem = { kind: 'function'; cpu: FirmwareCpu; entry: number } | { kind: 'parameter'; id: string };

const LIMIT = 30;

export interface ExploreDeps {
  host?: FirmwareExploreHost;
  source?: TargetBinding;
  imageRevision?: unknown;
  imageFor(source: TargetBinding): Promise<string | undefined>;
}

export type ExploreModel = ReturnType<typeof createExploreModel>;

export function createExploreModel(deps: ExploreDeps) {
  const [visited, setVisited] = createSignal(false);
  const [chosen, setChosen] = createSignal<string>();
  const [text, setText] = createSignal('');
  const [cpu, setCpu] = createSignal<FirmwareCpu>();
  const [namedOnly, setNamedOnly] = createSignal(false);
  const [item, setItem] = createSignal<ExploreItem>();
  const [fromProfile, setFromProfile] = createSignal(false);
  const [checks, setChecks] = createSignal(0);

  const [releases] = createResource(
    () => visited() && deps.host,
    (from) => from.releases(),
  );
  const imageRequest = createMemo(() => {
    const source = deps.source;
    if (!visited() || chosen() || !source || source.target.kind === 'none') return;
    return { source, revision: deps.imageRevision };
  });
  const [image] = createResource(imageRequest, async (request) => ({
    hash: await deps.imageFor(request.source).catch(() => undefined),
  }));
  /** The chosen release, else the target's once it is identified, else the first. */
  const release = createMemo(() => {
    if (chosen()) return chosen();
    const all = settled(releases) ?? [];
    const matched = imageRequest() ? settled(image)?.hash?.toLowerCase() : undefined;
    return (all.find((entry) => entry.sha256 === matched) ?? all[0])?.sha256;
  });

  const [databases] = createResource(
    () => {
      const sha256 = release();
      const host = deps.host;
      return !!host && !!sha256 && { host, sha256, check: checks() };
    },
    (request) => request.host.databases(request.sha256),
  );
  const [results] = createResource(
    () => {
      const sha256 = release();
      const host = deps.host;
      if (!host || !sha256 || !text().trim()) return false;
      const query = { text: text(), cpu: cpu(), namedOnly: namedOnly(), limit: LIMIT };
      return { host, sha256, query, check: checks() };
    },
    (request) => request.host.search(request.sha256, request.query),
  );
  const [page] = createResource(
    () => {
      const sha256 = release();
      const open = item();
      const host = deps.host;
      return !!host && !!sha256 && !!open && { host, sha256, open, check: checks() };
    },
    async ({ host: from, sha256, open }) => {
      if (open.kind === 'parameter') {
        const parameter = await from.parameter(sha256, open.id);
        return { open, parameter, function: null };
      }
      return { open, parameter: null, function: await from.function(sha256, open.cpu, open.entry) };
    },
  );

  return {
    releases,
    release,
    databases,
    results,
    page,
    text,
    cpu,
    namedOnly,
    item,
    fromProfile,
    setText,
    setCpu,
    setNamedOnly,
    /** The tab is on screen: from now on it asks the host. */
    visit: () => setVisited(true),
    /** Ask again, after a database was built. */
    check: () => setChecks((count) => count + 1),
    /** What is open stays of its release, even when the target is identified later. */
    open(next: ExploreItem) {
      setChosen(release());
      setItem(next);
    },
    /** Another release starts with nothing open. */
    chooseRelease(sha256: string) {
      if (sha256 === release()) return;
      setItem(undefined);
      setChosen(sha256);
    },
    /** A function of a release, which may be another one: the pair of the other device. */
    openIn(sha256: string, next: ExploreItem) {
      setChosen(sha256);
      setItem(next);
    },
    /** A hotspot of a profile; the page offers the way back until another request. */
    openFromProfile(sha256: string, entry: number) {
      setChosen(sha256);
      setItem({ kind: 'function', cpu: 'sharc', entry });
      setFromProfile(true);
    },
    leaveProfile: () => setFromProfile(false),
  };
}
