// The read-only source of a library module, in a panel at the right of the Transfer page: the module's files (the site ships module.toml,
// README.md and src/**) and the chosen one as text. No editor. Opened by the Source link of a library row (ModulesMode.tsx); Esc or Close shuts it.
import { For, Show, createEffect, createResource, createSignal, on, onCleanup, onMount, type JSX } from 'solid-js';
import { errorLine } from '../../src/modules/backend.ts';
import { useTransferApp } from '../../src/transfer/app-context.ts';

export default function SourcePanel(): JSX.Element {
  const { sourceId } = useTransferApp().state;
  return <Show when={sourceId()}>{(id) => <Panel id={id()} />}</Show>;
}

function Panel(props: { id: string }): JSX.Element {
  const { env, state } = useTransferApp();
  const { setSourceId } = state;
  const files = () => env.source?.files(props.id) ?? [];
  // module.toml first, then the README, then the code: the order the site ships
  const [path, setPath] = createSignal(files().find((f) => f.startsWith('src/')) ?? files()[0] ?? '');
  createEffect(
    on(
      () => props.id,
      () => setPath(files().find((f) => f.startsWith('src/')) ?? files()[0] ?? ''),
      { defer: true },
    ),
  );
  const [text] = createResource(
    () => ({ id: props.id, path: path() }),
    async (k) => {
      if (!k.path) return '';
      try {
        return await env.source!.read(k.id, k.path);
      } catch (e) {
        return `Could not load ${k.path}: ${errorLine(e)}`;
      }
    },
  );
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') setSourceId(undefined);
  };
  onMount(() => window.addEventListener('keydown', onKey));
  onCleanup(() => window.removeEventListener('keydown', onKey));
  return (
    <aside class="source" aria-label={`Source of ${props.id}`}>
      <header class="sourcehead">
        <h3>Source</h3>
        <span class="meta">{props.id}</span>
        <span class="sp" />
        <button type="button" class="act small" onClick={() => setSourceId(undefined)}>
          Close
        </button>
      </header>
      <ul class="sourcefiles" aria-label="Files">
        <For each={files()}>
          {(f) => (
            <li>
              <button
                type="button"
                aria-current={f === path() ? 'true' : undefined}
                classList={{ on: f === path() }}
                onClick={() => setPath(f)}
              >
                {f}
              </button>
            </li>
          )}
        </For>
      </ul>
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- a long source text scrolls in this block: keyboard users scroll it only if it takes focus */}
      <pre class="sourcetext" tabindex={0} aria-label={path()}>
        {text.loading ? 'Loading…' : text()}
      </pre>
    </aside>
  );
}
