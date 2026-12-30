import { For, Show, createEffect, createMemo, createSignal, onCleanup } from 'solid-js';
import { useQuery, type Live, type ModulePageProps, type QueryOutcome } from '@digi/module-ui';
import { Button, ErrorLine, SettingsGroup, SettingsList } from '@digi/module-ui/ui';
import ActionRow from './ActionRow';
import { actionId, moduleGroups } from './actions';
import { Shortcuts, type Action, type Key } from './gen/shortcuts_pb.js';
import { readActions, readKeys } from './read-pages';
import { queryErrorText } from './shortcut-text';
import { writeResult, type WriteResult } from './write-result';
import './shortcuts.css';

/** The shortcuts of the loaded modules, by module, as the device has them. */
export default function Panel(props: ModulePageProps) {
  // oxlint-disable-next-line solid/reactivity -- the client belongs to the page and does not change while it is open
  const service = props.client.service(Shortcuts);
  const list = useQuery(() => readActions(service));
  // the keys are those of the instrument: read until the device has given them once
  const keyRead: Live<QueryOutcome<Key[]>> = useQuery(() => readKeys(service), { paused: () => keyRead()?.ok === true });

  // a later read that fails keeps what is shown
  const actions = createMemo<Action[] | undefined>((last) => {
    const out = list();
    return out?.ok ? out.value : last;
  });
  const keys = () => {
    const out = keyRead();
    return out?.ok ? out.value : undefined;
  };
  const failure = () => {
    for (const out of [list(), keyRead()]) if (out && !out.ok) return queryErrorText(out.error);
    return '';
  };
  const byId = createMemo(() => new Map(actions()?.map((action) => [actionId(action), action])));
  const groups = createMemo(() => moduleGroups(actions() ?? []));

  /** The action whose form is open, with its label for when its module goes. */
  const [editing, setEditing] = createSignal<{ id: string; label: string }>();
  const [notice, setNotice] = createSignal<{ id: string; result: WriteResult }>();
  const [gone, setGone] = createSignal('');
  const [resetting, setResetting] = createSignal(false);
  let open = true;
  onCleanup(() => {
    open = false;
  });

  createEffect(() => {
    const edited = editing();
    if (!edited || !actions() || byId().has(edited.id)) return;
    setEditing(undefined);
    setGone(`${edited.label} is not loaded now. Nothing was saved.`);
  });

  const begin = (action: Action) => {
    setGone('');
    setNotice(undefined);
    setEditing({ id: actionId(action), label: action.label });
  };

  async function reset(action: Action) {
    setGone('');
    setNotice(undefined);
    setResetting(true);
    const out = await service.reset({ module: action.module, action: action.action });
    if (!open) return;
    setResetting(false);
    setNotice({ id: actionId(action), result: writeResult(out) });
  }

  return (
    <div class="sm-page">
      <Show when={list.lost()}>
        <ErrorLine message="The instrument stopped answering. The page keeps trying." />
      </Show>
      <Show when={gone()}>
        <ErrorLine message={gone()} />
      </Show>
      <Show
        when={actions() && keys()}
        fallback={
          <div class="sm-wait">
            <Show when={failure()} fallback={<p role="status">Reading the shortcuts…</p>}>
              <ErrorLine message={failure()} />
              <Button
                onClick={() => {
                  list.refresh();
                  keyRead.refresh();
                }}
              >
                Try again
              </Button>
            </Show>
          </div>
        }
      >
        <Show when={groups().size} fallback={<p class="sm-empty">No loaded module has shortcuts.</p>}>
          <For each={[...groups().keys()]}>
            {(module) => (
              <SettingsGroup title={groups().get(module)?.name ?? ''}>
                <SettingsList aria-label={groups().get(module)?.name ?? ''}>
                  <For each={groups().get(module)?.ids}>
                    {(id) => (
                      // the row stays while its action does: an open form keeps what the user chose
                      <Show when={byId().get(id)}>
                        {(action) => (
                          <ActionRow
                            service={service}
                            action={action()}
                            keys={keys()!}
                            editing={editing()?.id === id}
                            notice={notice()?.id === id ? notice()!.result : undefined}
                            busy={resetting()}
                            lost={list.lost()}
                            onEdit={() => begin(action())}
                            onReset={() => void reset(action())}
                            onSaved={(result) => {
                              setEditing(undefined);
                              setNotice({ id, result });
                            }}
                            onCancel={() => setEditing(undefined)}
                          />
                        )}
                      </Show>
                    )}
                  </For>
                </SettingsList>
              </SettingsGroup>
            )}
          </For>
        </Show>
      </Show>
    </div>
  );
}
