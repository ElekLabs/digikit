/** The name of the script, Save, and the saved scripts. */
import { Button, ErrorLine, TextInput } from '@digi/module-ui/ui';
import { For, Show, createEffect, createMemo } from 'solid-js';
import AskFirst, { type Asking } from './AskFirst';
import type { ScriptDraft, Ticket } from './script-draft';
import type { SavedScript } from './saved-listing';
import { MAX_SAVED, MESSAGES, type Opened, type ScriptLibrary } from './script-library';
import { scriptNameProblem } from './script-name';
import { SHIPPED } from './shipped-scripts';

const NO_ERRORS = 'Fix the errors in the script first.';

export interface Saving {
  library: ScriptLibrary;
  /** Why the device cannot be used now, or undefined; `retry` reads it again. */
  off: () => { why: string; retry?: () => void } | undefined;
  /** `scripts_revision` of the device. */
  revision: () => number | undefined;
}

export default function ScriptFiles(props: Saving & { draft: ScriptDraft; asking: Asking; errors: boolean; onOpen: (text: string) => void }) {
  // oxlint-disable-next-line solid/reactivity -- these objects do not change
  const { library, draft, asking } = props;
  let list!: HTMLElement;
  const name = () => draft.name().trim();
  // memos: the state of the device changes with each pass, and a listing is a card request
  const off = createMemo(() => props.off());
  const revision = createMemo(() => props.revision());
  const why = () =>
    off()?.why ??
    library.notReady() ??
    scriptNameProblem(name(), Object.keys(SHIPPED)) ??
    (props.errors ? NO_ERRORS : undefined) ??
    (library.full(name()) ? `There are already ${MAX_SAVED} saved scripts. Delete one first.` : undefined);

  createEffect(() => {
    revision();
    if (!off()) void library.refresh();
  });

  const save = async (as: string) => {
    asking.drop();
    const ticket = draft.ticket();
    const saved = await library.save(as, ticket.text);
    if (saved) draft.saved(ticket, saved);
  };
  const askToSave = (from: HTMLElement) => {
    // the field can change while the question waits
    const as = name();
    const other = library.find(as);
    if (!other || draft.isOf(other.name)) return void save(as);
    asking.ask({ at: 'save', text: `Replace the saved script ${other.name}?`, action: 'Replace', run: () => void save(as) }, from);
  };

  const take = (ticket: Ticket, script: string, opened: Opened, from: HTMLElement) => {
    const result = draft.opened(ticket, script, opened);
    if (result === 'taken') props.onOpen(opened.text);
    // typed while the card was read: ask again
    if (result === 'edited') asking.ask({ at: `open ${script}`, text: 'Replace your script?', action: 'Replace', run: () => take(draft.opening(), script, opened, from) }, from);
  };
  const open = async (script: string, from: HTMLElement) => {
    asking.drop();
    const ticket = draft.opening();
    const opened = await library.open(script);
    if (opened) take(ticket, script, opened, from);
  };
  const askToOpen = (script: string, from: HTMLElement) => {
    if (!draft.changed()) return void open(script, from);
    asking.ask({ at: `open ${script}`, text: 'Replace your script?', action: 'Replace', run: () => void open(script, from) }, from);
  };

  const remove = async (script: string) => {
    if (await library.delete(script)) draft.deleted(script);
    // its row is gone, so the focus needs a place
    list.focus();
  };
  const askToRemove = (script: string, from: HTMLElement) =>
    asking.ask({ at: `delete ${script}`, text: `Delete ${script}? Tracks that use it play all their trigs.`, action: 'Delete', run: () => void remove(script) }, from);

  const note = (script: SavedScript) => {
    if (!script.hasText) return 'It has no text on the card, so you cannot open it.';
    return script.hasScript ? undefined : 'The device cannot play it yet. Open it and save it again.';
  };

  return (
    <>
      <div class="mt-save">
        <span class="mt-name">
          <span class="mt-label" id="mt-name-label">
            Name
          </span>
          <TextInput
            aria-labelledby="mt-name-label"
            value={draft.name()}
            autocomplete="off"
            spellcheck={false}
            onInput={(event) => {
              // a question about the old name goes
              asking.drop();
              draft.rename(event.currentTarget.value);
            }}
          />
        </span>
        <Button variant="primary" disabled={why() !== undefined || library.busy()} aria-describedby="mt-save-why" onClick={(event) => askToSave(event.currentTarget)}>
          Save
        </Button>
        <Show when={draft.changed()}>
          <span class="mt-unsaved">Not saved</span>
        </Show>
        <span class="mt-hint" id="mt-save-why">
          {why()}
        </span>
        <AskFirst asking={asking} at="save" />
      </div>
      <p class="mt-hint" role="status">
        {library.slow() ?? draft.behind() ?? (draft.justSaved() ? 'Saved. Choose it as a generator in Tracks.' : '')}
      </p>
      <Show when={library.error()}>{(error) => <ErrorLine message={error()} />}</Show>
      <section class="mt-saved" aria-labelledby="mt-saved-title" tabindex="-1" ref={list}>
        <h3 class="mt-title" id="mt-saved-title">
          Saved scripts
        </h3>
        <Show
          when={!off()}
          fallback={
            <>
              <p class="mt-hint">{off()?.why}</p>
              <Show when={off()?.retry}>{(retry) => <Button onClick={() => retry()()}>Try again</Button>}</Show>
            </>
          }
        >
          <Show when={library.unlisted()}>
            <ErrorLine message={MESSAGES.unlisted} />
            <Button onClick={() => void library.refresh()}>Try again</Button>
          </Show>
          <Show
            when={library.scripts()}
            fallback={
              <Show when={!library.unlisted()}>
                <p class="mt-hint">{MESSAGES.listing}</p>
              </Show>
            }
          >
            {(scripts) => (
              <Show when={scripts().length > 0} fallback={<p class="mt-hint">No saved scripts yet.</p>}>
                <ul>
                  {/* by name, so that a new listing keeps the rows and the focus */}
                  <For each={scripts().map((s) => s.name)}>
                    {(script) => (
                      <li>
                        <span class="mt-saved-name">{script}</span>
                        <Button aria-label={`Open ${script}`} disabled={!library.find(script)?.hasText} onClick={(event) => askToOpen(script, event.currentTarget)}>
                          Open
                        </Button>
                        <Button aria-label={`Delete ${script}`} disabled={library.busy() || library.unusable() !== undefined} onClick={(event) => askToRemove(script, event.currentTarget)}>
                          Delete
                        </Button>
                        <Show when={library.find(script)}>{(found) => <span class="mt-hint">{note(found())}</span>}</Show>
                        <AskFirst asking={asking} at={`open ${script}`} />
                        <AskFirst asking={asking} at={`delete ${script}`} />
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            )}
          </Show>
        </Show>
      </section>
    </>
  );
}
