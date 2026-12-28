// What is wrong with a database, and the command that fixes it.
import { For, Show, createSignal, type JSX } from 'solid-js';
import type { FirmwareDatabase } from '@digi/workbench-core/host/firmware-index.ts';
import { copyToClipboard } from '@digi/workbench-core/clipboard.ts';
import { processorName } from './names';

export default function Databases(props: { all: FirmwareDatabase[]; check(): void }): JSX.Element {
  const [copied, setCopied] = createSignal('');
  return (
    <For each={props.all.filter((database) => database.state !== 'ready')}>
      {(database) => (
        <section class="explore-database" aria-label={`${processorName[database.cpu]} database`}>
          <p>
            <strong>{processorName[database.cpu]} database.</strong> {database.message}
          </p>
          <p class="explore-muted">{database.path}</p>
          <Show when={database.command}>
            {(command) => (
              <div class="explore-command">
                <code>{command()}</code>
                <button
                  type="button"
                  onClick={() =>
                    void copyToClipboard(command()).then(
                      () => setCopied(command()),
                      () => {},
                    )
                  }
                >
                  {copied() === command() ? 'Copied' : 'Copy'}
                </button>
                <button type="button" onClick={props.check}>
                  Check Again
                </button>
              </div>
            )}
          </Show>
          <Show when={database.command}>
            <p class="explore-muted">Run it in the repository's folder.</p>
          </Show>
        </section>
      )}
    </For>
  );
}
