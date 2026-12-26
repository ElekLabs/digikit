import { For, Match, Show, Switch, createEffect, createMemo, createSignal, on } from 'solid-js';
import { useQuery, type ModuleClient } from '@digi/module-ui';
import { Button, StatusChip } from '@digi/module-ui/ui';
import { ProjectManager, type GetModulesReply, type GetReply, type Module } from './gen/project_manager_pb.js';
import { createPages } from './paged';
import ProjectRaw from './ProjectRaw';
import ProjectSettings from './ProjectSettings';
import { hex32, queryErrorText, slotNumber } from './project-text';

type Shown = { state: 'loading' } | { state: 'error'; text: string } | { state: 'missing' } | { state: 'found'; reply: GetReply };

/** The details of the selected project, as the device has it now. While the device reads a project's file the reply says `loading`, and
 * the page shows that until it does not. */
export default function ProjectDetails(props: { client: ModuleClient; slot: number }) {
  // oxlint-disable-next-line solid/reactivity -- the client belongs to the page and does not change while it is open
  const service = props.client.service(ProjectManager);
  const get = useQuery(() => service.get({ slot: props.slot }));
  const shown = createMemo((): Shown => {
    const result = get();
    if (!result) return { state: 'loading' };
    if (!result.ok) return { state: 'error', text: queryErrorText(result.error) };
    const reply = result.value;
    if (reply.loading) return { state: 'loading' };
    return reply.found ? { state: 'found', reply } : { state: 'missing' };
  });
  // the module whose saved settings are open
  const [open, setOpen] = createSignal<string>();
  // where each page of the module list past the first starts, asked for with "More"
  const [starts, setStarts] = createSignal<number[]>([]);
  const pages = createPages<GetModulesReply>();
  const more = createMemo((): Module[] => starts().flatMap((start) => pages.get(start)?.reply?.modules ?? []));
  const lastPage = () => {
    const start = starts()[starts().length - 1];
    return start === undefined ? undefined : pages.get(start);
  };
  const moreState = () => {
    if (!starts().length) return 'idle';
    const page = lastPage();
    if (page?.failure) return 'error';
    return !page?.reply || page.reply.loading ? 'loading' : 'idle';
  };
  const moreError = () => lastPage()?.failure;
  // which view of the project is shown
  const [tab, setTab] = createSignal<'details' | 'raw'>('details');

  // another project: nothing is open
  createEffect(
    on(
      () => props.slot,
      () => {
        setOpen(undefined);
        setStarts([]);
      },
      { defer: true },
    ),
  );

  /** Ask for the next page of the module list, from the number of modules shown; on a failure, ask for that page again. */
  const askMore = () => {
    const page = lastPage();
    if (page?.failure) return page.retry();
    setStarts((now) => [...now, (found()?.modules.length ?? 0) + more().length]);
  };
  const found = () => {
    const now = shown();
    return now.state === 'found' ? now.reply : undefined;
  };
  const failure = () => {
    const now = shown();
    return now.state === 'error' ? now.text : undefined;
  };

  return (
    <section class="pm-details" aria-label="Project details">
      <For each={starts()}>
        {(start) => {
          pages.usePage(
            start,
            () => service.getModules({ slot: props.slot, start }),
            (result) => (result.ok ? '' : queryErrorText(result.error)),
          );
          return null;
        }}
      </For>
      <Switch>
        <Match when={shown().state === 'loading'}>
          <div class="pm-skeleton" role="status">
            <span class="pm-sr">Loading…</span>
            <span class="pm-bar big" />
            <span class="pm-bar" />
            <span class="pm-bar" />
            <span class="pm-bar short" />
          </div>
        </Match>
        <Match when={failure()}>
          {(text) => (
            <p class="pm-error" role="alert">
              {text()}
            </p>
          )}
        </Match>
        <Match when={shown().state === 'missing'}>
          <p class="pm-empty">The device has no data for project {slotNumber(props.slot)}.</p>
        </Match>
        <Match when={found()}>
          {(reply) => (
            <>
              <h2 class="pm-heading">
                <span class="pm-number">{slotNumber(reply().slot)}</span>
                <span>{reply().name || 'no name'}</span>
              </h2>
              <dl class="pm-facts">
                <dt>Slot</dt>
                <dd>{slotNumber(reply().slot)}</dd>
                <dt>Write counter</dt>
                <dd>{reply().counter}</dd>
                <dt>Save stamp</dt>
                <dd>{hex32(reply().stamp)}</dd>
              </dl>
              <div class="pm-tabs" role="tablist">
                <Button role="tab"  aria-selected={tab() === 'details'} onClick={() => setTab('details')}>
                  Details
                </Button>
                <Button role="tab"  aria-selected={tab() === 'raw'} onClick={() => setTab('raw')}>
                  Raw
                </Button>
              </div>
              {/* keyed: a save on the device moves the write counter, and the file is read again */}
              <Show when={tab() === 'raw' && `${reply().slot}:${reply().counter}`} keyed>
                <ProjectRaw client={props.client} slot={reply().slot} />
              </Show>
              <Show when={tab() === 'details'}>
              <h4>Modules</h4>
              <Show when={reply().modules.length + more().length} fallback={<p class="pm-empty">No modules.</p>}>
                <ul class="pm-rows">
                  <For each={[...reply().modules, ...more()]}>
                    {(module) => (
                      <>
                      {/* oxlint-disable-next-line jsx-a11y/click-events-have-key-events -- the module button inside takes the keyboard; its click bubbles to the row */}
                      <li class="pm-module" classList={{ sel: open() === module.id }} onClick={() => setOpen((now) => (now === module.id ? undefined : module.id))}>
                        <span class="pm-twisty" aria-hidden="true">
                          {open() === module.id ? '▾' : '▸'}
                        </span>
                        <span class="pm-name">
                          <button type="button" class="pm-nm pm-project" aria-expanded={open() === module.id}>
                            {module.id}
                          </button>
                          <StatusChip tone={module.loaded ? 'ok' : 'muted'}>{module.loaded ? 'loaded' : 'not loaded'}</StatusChip>
                        </span>
                        <span class="pm-size">
                          {module.settings} {module.settings === 1 ? 'setting' : 'settings'}
                        </span>
                      </li>
                      <Show when={open() === module.id}>
                        <Show
                          when={module.settings > 0}
                          fallback={
                            <li class="pm-setting">
                              <span class="pm-empty">No settings saved.</span>
                            </li>
                          }
                        >
                          <ProjectSettings
                            client={props.client}
                            slot={reply().slot}
                            module={module.id}
                            version={reply().counter}
                            onChanged={get.refresh}
                          />
                        </Show>
                      </Show>
                      </>
                    )}
                  </For>
                  <Show when={moreState() === 'error'}>
                    <li class="pm-module" role="alert">
                      <span class="pm-error">{moreError()}</span>
                    </li>
                  </Show>
                  <Show when={reply().modules.length + more().length < reply().moduleTotal}>
                    <li class="pm-module">
                      <button
                        type="button"
                        class="act small pm-more"
                        disabled={moreState() === 'loading'}
                        onClick={askMore}
                      >
                        {moreState() === 'error' ? 'Try again' : 'More modules'}
                      </button>
                    </li>
                  </Show>
                </ul>
              </Show>
              </Show>
            </>
          )}
        </Match>
      </Switch>
    </section>
  );
}
