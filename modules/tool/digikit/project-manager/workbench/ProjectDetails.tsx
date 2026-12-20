import { For, Match, Show, Switch, createEffect, createSignal, on, onCleanup } from 'solid-js';
import type { ModuleClient } from '@digi/module-ui';
import { Button, StatusChip } from '@digi/module-ui/ui';
import { ProjectManager, type GetReply, type Module } from './gen/project_manager_pb.js';
import ProjectRaw from './ProjectRaw';
import ProjectSettings from './ProjectSettings';
import { hex32, queryErrorText, slotNumber } from './project-text';

/** How long to wait before asking again for a project the device is still reading. */
export const LOADING_RETRY_MS = 200;

type Shown = { state: 'loading' } | { state: 'error'; text: string } | { state: 'missing' } | { state: 'found'; reply: GetReply };

/** The details of the selected project. While the device reads a project's file the reply says `loading`: the page asks again every
 * LOADING_RETRY_MS until it does not, and stops when the selection changes or the page closes. */
export default function ProjectDetails(props: { client: ModuleClient; slot: number }) {
  // oxlint-disable-next-line solid/reactivity -- the client belongs to the page and does not change while it is open
  const service = props.client.service(ProjectManager);
  const [shown, setShown] = createSignal<Shown>({ state: 'loading' });
  // the module whose saved settings are open, and how many times the project was read again because it changed
  const [open, setOpen] = createSignal<string>();
  const [reads, setReads] = createSignal(0);
  // the modules past the first page of the Get reply, asked for with "More"; `moreState` is the ask in flight or its failure
  const [more, setMore] = createSignal<Module[]>([]);
  const [moreState, setMoreState] = createSignal<'idle' | 'loading' | 'error'>('idle');
  const [moreError, setMoreError] = createSignal('');
  // which view of the project is shown
  const [tab, setTab] = createSignal<'details' | 'raw'>('details');

  createEffect(
    on(
      [() => props.slot, reads],
      ([slot]) => {
        let active = true;
        let timer: ReturnType<typeof setTimeout> | undefined;
        onCleanup(() => {
          active = false;
          clearTimeout(timer);
        });
        setShown({ state: 'loading' });
        setMore([]);
        setMoreState('idle');
        const ask = async () => {
          const result = await service.get({ slot });
          if (!active) return;
          if (!result.ok) return setShown({ state: 'error', text: queryErrorText(result.error) });
          const reply = result.value;
          if (reply.loading) {
            setShown({ state: 'loading' });
            timer = setTimeout(() => void ask(), LOADING_RETRY_MS);
          } else setShown(reply.found ? { state: 'found', reply } : { state: 'missing' });
        };
        void ask();
      },
    ),
  );
  // another project: nothing is open
  createEffect(
    on(
      () => props.slot,
      () => setOpen(undefined),
      { defer: true },
    ),
  );

  /** Ask for the next page of the module list: from the number of modules shown. The device may still be reading the project's file (`loading`): ask again. */
  const askMore = async (slot: number) => {
    setMoreState('loading');
    const start = (found()?.modules.length ?? 0) + more().length;
    const result = await service.getModules({ slot, start });
    if (slot !== found()?.slot) return;
    if (!result.ok) {
      setMoreError(queryErrorText(result.error));
      return setMoreState('error');
    }
    if (result.value.loading) {
      setTimeout(() => void askMore(slot), LOADING_RETRY_MS);
      return;
    }
    setMore((have) => [...have, ...result.value.modules]);
    setMoreState('idle');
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
              <Show when={tab() === 'raw'}>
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
                            onChanged={() => setReads((n) => n + 1)}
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
                        onClick={() => void askMore(reply().slot)}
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
