// The Firmware page: its tabs and what is open in each. The shell says when the page is shown and passes one request (open the flash
// page, or a function, which opens in Explore when its database has views and else in the catalog); a new tab
// is one more entry in the list below.
import { For, Show, createComputed, createSignal, on, type JSX } from 'solid-js';
import Segmented from '@digi/workbench-core/ui/components/Segmented.tsx';
import FirmwarePage from '@digi/workbench-core/ui/firmware/FirmwarePage.tsx';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import FirmwareCatalog, { type CatalogSelection } from './FirmwareCatalog';
import ExploreView from './explore/ExploreView';
import ReleaseBar from './explore/ReleaseBar';
import { createExploreModel } from './explore/model';

export type FirmwareTabId = 'flash' | 'catalog' | 'explore';

/** What the shell asks of the page: the flash page, or a release or a function of it. Each new object is a new request. */
export type FirmwareRequest = { tab: 'flash' } | CatalogSelection;

/** Why `tab` cannot be opened on this host, or undefined when it can. */
export function firmwareTabUnavailable(host: Host, tab: FirmwareTabId): string | undefined {
  if (tab === 'catalog' && !host.symbols?.catalogFrame) return 'The catalog needs the desktop app.';
  if (tab === 'explore' && !host.symbols?.explore) return 'Explore needs the desktop app.';
  return undefined;
}

interface FirmwareTab {
  id: FirmwareTabId;
  label: string;
  view(): JSX.Element;
  /** What the tab puts at the end of the row of tabs. */
  aside?(): JSX.Element;
}

export default function FirmwareWorkspace(props: {
  shown: boolean;
  host: Host;
  request?: FirmwareRequest;
  source?: TargetBinding;
  imageRevision?: unknown;
  imageFor(source: TargetBinding): Promise<string | undefined>;
  settings(): void;
  /** Back to the profile the open function came from. */
  backToProfile(): void;
}): JSX.Element {
  const [tab, setTab] = createSignal<FirmwareTabId>('flash');
  const [selection, setSelection] = createSignal<CatalogSelection>();
  const [fromProfile, setFromProfile] = createSignal(false);
  const explore = createExploreModel({
    get host() {
      return props.host.symbols?.explore;
    },
    get source() {
      return props.source;
    },
    get imageRevision() {
      return props.imageRevision;
    },
    imageFor: (source) => props.imageFor(source),
  });

  // The latest request or choice of a tab wins over a question about a function that is still out.
  let latest = 0;
  function showCatalog(request: CatalogSelection) {
    setSelection(request);
    setFromProfile(request.path !== undefined && request.entry !== undefined);
    setTab('catalog');
  }
  /** A hotspot of a profile: its function page when the database answers, else the catalog. */
  async function showHotspot(request: CatalogSelection & { entry: number }) {
    const asked = latest;
    const found = await props.host.symbols?.explore?.function(request.sha256, 'sharc', request.entry).catch(() => null);
    if (asked !== latest) return;
    if (!found) return showCatalog(request);
    explore.openFromProfile(request.sha256, request.entry);
    setTab('explore');
  }
  createComputed(
    on(
      () => props.request,
      (request) => {
        if (!request) return;
        latest++;
        explore.leaveProfile();
        if ('tab' in request) {
          setTab(request.tab);
          return;
        }
        const { entry, path } = request;
        if (props.host.symbols?.explore && entry !== undefined && path !== undefined) {
          void showHotspot({ ...request, entry });
        } else showCatalog(request);
      },
    ),
  );

  const tabs: readonly FirmwareTab[] = [
    { id: 'flash', label: 'Flash', view: () => <FirmwarePage /> },
    {
      id: 'catalog',
      label: 'Catalog',
      view: () => (
        <FirmwareCatalog
          symbols={props.host.symbols!}
          selection={selection()}
          source={props.source}
          imageRevision={props.imageRevision}
          imageFor={(source) => props.imageFor(source)}
          select={setSelection}
          settings={() => props.settings()}
          back={fromProfile() ? () => props.backToProfile() : undefined}
        />
      ),
    },
    {
      id: 'explore',
      label: 'Explore',
      view: () => (
        <ExploreView model={explore} back={explore.fromProfile() ? () => props.backToProfile() : undefined} />
      ),
      aside: () => <ReleaseBar model={explore} />,
    },
  ];
  const available = () => tabs.filter((item) => !firmwareTabUnavailable(props.host, item.id));
  const open = () => (available().some((item) => item.id === tab()) ? tab() : 'flash');

  return (
    <Show when={props.shown}>
      <div class="firmware-workspace">
        <Show when={available().length > 1}>
          <div class="firmware-tabs">
            <Segmented
              label="Firmware view"
              options={available()}
              value={open()}
              onChange={(next) => {
                latest++;
                setTab(next);
              }}
            />
            {tabs.find((item) => item.id === open())?.aside?.()}
          </div>
        </Show>
        <For each={tabs}>{(item) => <Show when={open() === item.id}>{item.view()}</Show>}</For>
      </div>
    </Show>
  );
}
