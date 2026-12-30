import { ErrorBoundary, Show, Suspense, createSignal, lazy } from 'solid-js';
import type { ModulePageProps } from '@digi/module-ui';
import { ErrorLine, Tabs, type Tab } from '@digi/module-ui/ui';
import TracksTab from './TracksTab';
import './mantra.css';

const TABS: readonly Tab<'tracks' | 'script'>[] = [
  { id: 'tracks', label: 'Tracks', panel: 'mt-tracks' },
  { id: 'script', label: 'Script', panel: 'mt-script' },
];

/** The Mantra page: the Tracks tab and the Script tab. The Script tab needs no device. */
export default function Panel(props: ModulePageProps) {
  // The editor and the compiler are large. A code-split build (the desktop app) loads them when the tab first opens.
  // The one-file page bundle holds them from the start.
  const ScriptTab = lazy(() => import('./script-editor/ScriptTab'));
  const [tab, setTab] = createSignal<'tracks' | 'script'>('tracks');
  // built on the first visit and then kept, so that a tab change keeps the text
  const [scriptOpened, setScriptOpened] = createSignal(false);
  const show = (id: 'tracks' | 'script') => {
    if (id === 'script') setScriptOpened(true);
    setTab(id);
  };

  return (
    <>
      <Tabs aria-label="Mantra" tabs={TABS} selected={tab()} onSelect={show} />
      <div id="mt-tracks" role="tabpanel" aria-labelledby="mt-tracks-tab" hidden={tab() !== 'tracks'}>
        <TracksTab client={props.client} />
      </div>
      <div id="mt-script" class="mt-script-tab" role="tabpanel" aria-labelledby="mt-script-tab" hidden={tab() !== 'script'}>
        <Show when={scriptOpened()}>
          <ErrorBoundary fallback={<ErrorLine message="The Script tab could not load. Reload the page to try again." />}>
            <Suspense
              fallback={
                <p class="mt-hint" role="status">
                  Loading the editor…
                </p>
              }
            >
              <ScriptTab />
            </Suspense>
          </ErrorBoundary>
        </Show>
      </div>
    </>
  );
}
