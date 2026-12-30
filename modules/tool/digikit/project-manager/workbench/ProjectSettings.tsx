import { For, Match, Show, Switch, createSignal } from 'solid-js';
import type { ModuleClient } from '@digi/module-ui';
import { Button } from '@digi/module-ui/ui';
import { ProjectManager, type GetSettingsReply } from './gen/project_manager_pb.js';
import { createPages } from './paged';
import { queryErrorText, valueView } from './project-text';

/** The rows of one module's saved settings in a project, to sit under the module's row. The first page is read when the rows are made;
 * "More" reads the reply's `next`. While the device reads the project's file the reply says `loading`. A project that changed since
 * `version` calls `onChanged`. */
export default function ProjectSettings(props: {
  client: ModuleClient;
  slot: number;
  module: string;
  version: number;
  onChanged: () => void;
}) {
  // oxlint-disable-next-line solid/reactivity -- the rows are made for one project, module and version and are removed when one changes
  const { client, slot, module, version, onChanged } = props;
  const service = client.service(ProjectManager);
  const [cursors, setCursors] = createSignal([0]);
  const pages = createPages<GetSettingsReply>();
  const entries = () =>
    cursors().flatMap((cursor) => {
      const reply = pages.get(cursor)?.reply;
      return reply && !reply.loading && !reply.changed ? reply.entries : [];
    });
  const last = () => pages.get(cursors()[cursors().length - 1]!);
  const next = () => last()?.reply?.next ?? 0;
  const state = () => {
    const page = last();
    if (page?.failure) return 'error';
    if (!page?.reply || page.reply.loading || page.reply.changed) return 'loading';
    return page.reply.found ? 'ready' : 'missing';
  };

  return (
    <>
      <For each={cursors()}>
        {(cursor) => {
          pages.usePage(
            cursor,
            async () => {
              const result = await service.getSettings({ slot, module, version, cursor });
              if (result.ok && result.value.changed) onChanged();
              return result;
            },
            (result) => (result.ok ? '' : queryErrorText(result.error)),
          );
          return null;
        }}
      </For>
      <For each={entries()}>
        {(entry) => {
          const view = valueView(entry.value, entry.valueLength);
          return (
            <li class="pm-setting">
              <span class="pm-name">
                <span class="pm-nm">{entry.key}</span>
              </span>
              <span class="pm-value" classList={{ hex: view.hex }}>
                {view.text}
                <Show when={view.truncated}>…</Show>
              </span>
              <Show when={view.truncated}>
                <span class="pm-size">{entry.valueLength} bytes</span>
              </Show>
            </li>
          );
        }}
      </For>
      <Switch>
        <Match when={state() === 'loading'}>
          <li class="pm-setting" role="status">
            <span class="pm-empty">Loading…</span>
          </li>
        </Match>
        <Match when={state() === 'missing'}>
          <li class="pm-setting">
            <span class="pm-empty">The project holds no settings for this module.</span>
          </li>
        </Match>
        <Match when={state() === 'error'}>
          <li class="pm-setting" role="alert">
            <span class="pm-error">{last()?.failure}</span>
            <Button onClick={() => last()?.retry()}>
              Try again
            </Button>
          </li>
        </Match>
        <Match when={next() > 0}>
          <li class="pm-setting">
            <Button class="pm-more" onClick={() => setCursors((now) => [...now, next()])}>
              More
            </Button>
          </li>
        </Match>
      </Switch>
    </>
  );
}
