// The Firmware page: its tabs and what is open in each. The shell says when the page is shown and passes one request (open the flash
// page, a function's page in Explore, or a release or function in the catalog); a new tab is one more entry in the list below.
import { For, Show, createComputed, createSignal, on, type JSX } from 'solid-js';
import type { FirmwareCpu } from '@digi/workbench-core/host/firmware-index.ts';
import Segmented from '@digi/workbench-core/ui/components/Segmented.tsx';
import FirmwarePage from '@digi/workbench-core/ui/firmware/FirmwarePage.tsx';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import FirmwareCatalog, { type CatalogSelection } from '../explore/catalog/FirmwareCatalog';
import ExploreView from '../explore/ExploreView';
import ReleaseBar from '../explore/ReleaseBar';
import { createExploration } from '../explore/exploration';

export type FirmwareTabId = 'flash' | 'catalog' | 'explore';

/** What the shell asks of the page. Each new object is a new request. */
export type FirmwareRequest =
  { tab: 'flash' } | { tab: 'explore'; sha256: string; cpu: FirmwareCpu; entry: number } | CatalogSelection;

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
  /** The place the request came from, by name, when there is a way back to it. */
  returnTo?: string;
  back(): void;
  databasesChanged?(): void;
}): JSX.Element {
  const [tab, setTab] = createSignal<FirmwareTabId>('flash');
  const [selection, setSelection] = createSignal<CatalogSelection>();
  const exploration = createExploration({
    get host() {
      return props.host.symbols?.explore;
    },
    get source() {
      return props.source;
    },
    get imageRevision() {
      return props.imageRevision;
    },
    databasesChanged: () => props.databasesChanged?.(),
    imageFor: (source) => props.imageFor(source),
  });

  createComputed(
    on(
      () => props.request,
      (request) => {
        if (!request) return;
        if (!('tab' in request)) {
          setSelection(request);
          setTab('catalog');
          return;
        }
        if (request.tab === 'explore') exploration.openFunction(request.sha256, request.cpu, request.entry);
        setTab(request.tab);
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
          back={props.returnTo === undefined ? undefined : () => props.back()}
          backTo={props.returnTo}
        />
      ),
    },
    {
      id: 'explore',
      label: 'Explore',
      view: () => (
        <ExploreView
          exploration={exploration}
          back={props.returnTo === undefined ? undefined : () => props.back()}
          backTo={props.returnTo}
        />
      ),
      aside: () => <ReleaseBar exploration={exploration} />,
    },
  ];
  const available = () => tabs.filter((item) => !firmwareTabUnavailable(props.host, item.id));
  const open = () => (available().some((item) => item.id === tab()) ? tab() : 'flash');

  return (
    <Show when={props.shown}>
      <div class="firmware-workspace">
        <Show when={available().length > 1}>
          <div class="firmware-tabs">
            <Segmented label="Firmware view" options={available()} value={open()} onChange={setTab} />
            {tabs.find((item) => item.id === open())?.aside?.()}
          </div>
        </Show>
        <For each={tabs}>{(item) => <Show when={open() === item.id}>{item.view()}</Show>}</For>
      </div>
    </Show>
  );
}
