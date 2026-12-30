import { For, Show, createSignal, onCleanup } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { LiveContext } from '@digi/module-ui';
import { ErrorLine, SettingsGroup } from '@digi/module-ui/ui';
import Segmented from '../components/Segmented.tsx';
import { formFields, modulePageTabs, type ModulePageTab } from '../../src/module-ui/module-page-tabs.ts';
import type { ModulePage } from '../../src/module-ui/module-page.ts';
import SettingField from './SettingField.tsx';
import './module-page.css';

const TAB_LABEL: Record<ModulePageTab, string> = { page: 'Page', settings: 'Settings' };

export default function ModulePageView(props: { page: ModulePage; current: () => boolean }) {
  let mounted = true;
  onCleanup(() => {
    mounted = false;
  });
  const client = props.page.open(() => mounted && props.current());
  const tabs = modulePageTabs(props.page.descriptor);
  const [tab, setTab] = createSignal<ModulePageTab | undefined>(tabs[0]);
  const fields = () => formFields(props.page.descriptor.schema);
  // a page with file lists or a page of its own uses the wide column of Transfer and Files; a form alone keeps the column of Settings
  const wide = () => !!client.Panel || tabs.includes('page');
  return (
    <main class="module-page" classList={{ wide: wide() }}>
      <header class="module-head">
        <h2>{props.page.descriptor.name}</h2>
        <Show when={tabs.length > 1}>
          <Segmented
            label="Module"
            options={tabs.map((id) => ({ id, label: TAB_LABEL[id] }))}
            value={tab() ?? tabs[0]!}
            onChange={setTab}
          />
        </Show>
      </header>
      {/* the reads of this view and of the panel and page in it end with the view */}
      <LiveContext.Provider value={client.live}>
        <Show when={client.error}>{(error) => <ErrorLine message={error()} />}</Show>
        <Show when={client.Panel}>{(panel) => <Dynamic component={panel()} />}</Show>
        <Show when={tab() === 'page' && client.Page}>{(page) => <Dynamic component={page()} />}</Show>
        <Show when={tab() === 'settings' && client.settings}>
          {(settings) => (
            <div class="module-settings">
              <SettingsGroup title="Settings">
                <For each={fields()}>{(field) => <SettingField field={field} settings={settings()} />}</For>
              </SettingsGroup>
            </div>
          )}
        </Show>
      </LiveContext.Provider>
    </main>
  );
}
