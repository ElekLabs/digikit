import { For, Show, createMemo, createSignal } from 'solid-js';
import type { ModuleClient } from '@digi/module-ui';
import { Button, StatusChip } from '@digi/module-ui/ui';
import { ProjectManager, type ListReply } from './gen/project_manager_pb.js';
import { createPages } from './paged';
import { projectTitle, queryErrorText } from './project-text';

type Items = ListReply['items'];

/** The projects of the device by number and name, a page of 16 at a time (`next` asks for the following page). */
export default function ProjectList(props: {
  client: ModuleClient;
  selected: number | undefined;
  onSelect: (slot: number) => void;
  /** The slots ticked for saving. */
  checked: ReadonlySet<number>;
  onCheck: (slot: number, on: boolean) => void;
  /** Called with the listed projects (slot and name) when "Save selected" is pressed. */
  onSave: (items: Items) => void;
  saving: boolean;
  /** The outcome of the last save, in words; empty before the first. */
  message: string;
}) {
  // oxlint-disable-next-line solid/reactivity -- the client belongs to the page and does not change while it is open
  const service = props.client.service(ProjectManager);
  // the first slot of each page asked for
  const [firsts, setFirsts] = createSignal([0]);
  const pages = createPages<ListReply>();
  const items = createMemo(() => firsts().flatMap((first) => pages.get(first)?.reply?.items ?? []));
  const last = () => pages.get(firsts()[firsts().length - 1]!);
  const next = () => last()?.reply?.next ?? 0;
  const failed = () =>
    firsts()
      .map((first) => pages.get(first))
      .find((page) => page?.failure);

  return (
    <section class="pm-list" aria-label="Projects">
      <For each={firsts()}>
        {(first) => {
          pages.usePage(
            first,
            () => service.list({ firstSlot: first }),
            (result) => (result.ok ? '' : queryErrorText(result.error)),
          );
          return null;
        }}
      </For>
      <div class="pm-list-head">
        <h3 class="pm-title">Projects</h3>
        <Button disabled={props.checked.size === 0 || props.saving}
          onClick={() => props.onSave(items().filter((item) => props.checked.has(item.slot)))}
        >
          Save selected
        </Button>
      </div>
      <Show when={props.message}>
        <p class="pm-save-message" role="status">
          {props.message}
        </p>
      </Show>
      <Show when={items().length}>
        <ul class="pm-rows">
          <For each={items()}>
            {(item) => (
              // oxlint-disable-next-line jsx-a11y/click-events-have-key-events -- the project button inside takes the keyboard; its click bubbles to the row
              <li classList={{ sel: props.selected === item.slot }} onClick={() => props.onSelect(item.slot)}>
                <input
                  type="checkbox"
                  class="pm-check"
                  aria-label={`Select ${projectTitle(item.slot, item.name)}`}
                  checked={props.checked.has(item.slot)}
                  onClick={(event) => event.stopPropagation()}
                  onChange={(event) => props.onCheck(item.slot, event.currentTarget.checked)}
                />
                <span class="pm-name">
                  <button type="button" class="pm-nm pm-project" aria-pressed={props.selected === item.slot}>
                    {projectTitle(item.slot, item.name)}
                  </button>
                  <Show when={item.current}>
                    <StatusChip tone="ok">current</StatusChip>
                  </Show>
                  <Show
                    when={item.dataUnknown}
                    fallback={
                      <Show when={!item.hasData}>
                        <StatusChip tone="muted">no digikit data</StatusChip>
                      </Show>
                    }
                  >
                    <StatusChip tone="muted">…</StatusChip>
                  </Show>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={failed()}>
        {(page) => (
          <p class="pm-error" role="alert">
            {page().failure} <Button onClick={() => page().retry()}>Try again</Button>
          </p>
        )}
      </Show>
      <Show when={!failed() && next() > 0}>
        <Button class="pm-more" onClick={() => setFirsts((now) => [...now, next()])}>
          More projects
        </Button>
      </Show>
    </section>
  );
}
