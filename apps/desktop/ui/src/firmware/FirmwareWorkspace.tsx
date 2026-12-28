// The Firmware page: its tabs and what is open in each. The shell says when the page is shown and passes one request (open the flash
// page, or a function in the catalog); a new tab is one more entry in the list below.
import { For, Show, createComputed, createSignal, on, type JSX } from 'solid-js';
import Segmented from '@digi/workbench-core/ui/components/Segmented.tsx';
import FirmwarePage from '@digi/workbench-core/ui/firmware/FirmwarePage.tsx';
import { running } from '@digi/workbench-core/firmware/firmware-core.ts';
import { useFirmwareApp } from '@digi/workbench-core/transfer/app-context.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import FirmwareCatalog, { type CatalogSelection } from './FirmwareCatalog';

export type FirmwareTabId = 'flash' | 'catalog';

/** Open this function in the firmware views: a catalog selection, and the processor it is of when the caller knows. */
export type FunctionRequest = CatalogSelection & { cpu?: 'cf' | 'sharc' };
/** What the shell asks of the page. Each new object is a new request. */
export type FirmwareRequest = { tab: 'flash' } | FunctionRequest;

/** Why `tab` cannot be opened on this host, or undefined when it can. */
export function firmwareTabUnavailable(host: Host, tab: FirmwareTabId): string | undefined {
  if (tab === 'catalog' && !host.symbols?.catalogFrame) return 'The catalog needs the desktop app.';
  return undefined;
}

interface FirmwareTab {
  id: FirmwareTabId;
  label: string;
  /** The tab's view stays mounted, hidden, while this is true and another tab is open. */
  busy?(): boolean;
  view(): JSX.Element;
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
  const fw = useFirmwareApp();
  const [tab, setTab] = createSignal<FirmwareTabId>('flash');
  const [selection, setSelection] = createSignal<CatalogSelection>();
  const [fromProfile, setFromProfile] = createSignal(false);
  createComputed(
    on(
      () => props.request,
      (request) => {
        if (!request) return;
        if ('tab' in request) {
          setTab(request.tab);
          return;
        }
        setSelection(request);
        setFromProfile(request.path !== undefined && request.entry !== undefined);
        setTab('catalog');
      },
    ),
  );

  const tabs: readonly FirmwareTab[] = [
    // leaving the flash page while it sends cancels the send, so it stays mounted
    { id: 'flash', label: 'Flash', busy: () => running(fw.state.run()), view: () => <FirmwarePage /> },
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
  ];
  const available = () => tabs.filter((item) => !firmwareTabUnavailable(props.host, item.id));
  const open = () => (available().some((item) => item.id === tab()) ? tab() : 'flash');

  return (
    <Show when={props.shown}>
      <div class="firmware-workspace">
        <Show when={available().length > 1}>
          <div class="firmware-tabs">
            <Segmented label="Firmware view" options={available()} value={open()} onChange={setTab} />
          </div>
        </Show>
        <For each={tabs}>
          {(item) => (
            <Show when={open() === item.id || item.busy?.()}>
              <div style={{ display: open() === item.id ? 'contents' : 'none' }}>{item.view()}</div>
            </Show>
          )}
        </For>
      </div>
    </Show>
  );
}
