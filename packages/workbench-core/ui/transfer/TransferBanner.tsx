// The banner of the Transfer page: a sink of the Log. It lists the warnings and errors the last run wrote (the same entries the Log drawer shows,
// their text as written), offers the recovery the entries carry, and copies the same entries. The page's own error line (a failed read) is
// listed after them.
import { For, Show, createMemo, type JSX } from 'solid-js';
import CopyErrorButton from '../components/CopyErrorButton.tsx';
import { useTransferApp } from '../../src/transfer/app-context.ts';
import { recoveryOf } from '../../src/transfer/entry-data.ts';
import { copyText } from '../../src/log/log-text.ts';

export default function TransferBanner(props: {
  /** Try the read again. */
  onRetry: () => void;
  onFlash?: () => void;
  onEmulator?: () => void;
}): JSX.Element {
  const app = useTransferApp();
  const { env } = app;
  const { busy, banner, error, noRuntime } = app.state;
  const entries = createMemo(() => banner.entries());
  const recovery = () => recoveryOf(entries());
  const onRecover = () => {
    const action = recovery()?.action;
    return action === 'emulator' ? props.onEmulator : action === 'flash' ? props.onFlash : undefined;
  };
  const copy = () => [entries().length ? copyText(entries()) : '', error()].filter(Boolean).join('\n');
  return (
    <Show when={entries().length > 0 || error()}>
      <div class="err" role="alert">
        <div class="msg">
          <For each={entries()}>
            {(entry) => (
              <div data-level={entry.level}>
                {entry.text}
                <Show when={entry.detail}>
                  <div class="detail">{entry.detail}</div>
                </Show>
              </div>
            )}
          </For>
          <Show when={error()}>
            <div>{error()}</div>
          </Show>
        </div>
        <CopyErrorButton text={copy()} />
        <Show when={recovery() && onRecover()}>
          <button type="button" class="act small" onClick={() => onRecover()?.()}>
            {recovery()!.label}
          </button>
        </Show>
        <button type="button" class="act small" disabled={!!busy()} onClick={props.onRetry}>
          Try Again
        </button>
        <Show when={noRuntime() && app.target.target().kind === 'emulator' && env.extras?.reloadWithRuntime}>
          <button type="button" class="act small" onClick={() => env.extras?.reloadWithRuntime?.()}>
            Reload with Runtime
          </button>
        </Show>
      </div>
    </Show>
  );
}
