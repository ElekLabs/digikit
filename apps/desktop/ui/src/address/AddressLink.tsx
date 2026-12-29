// An address of running code: its name, a link to the function's page when there is one, and a button that copies
// the raw address. Without a page it is text: there is no dead link.
import { Show, createEffect, createSignal, onCleanup, useContext, type JSX } from 'solid-js';
import { hexAddress, type CodeAddress } from '@digi/dk-session/code-address';
import { AddressLinksContext } from './address-links';
import { addressText } from './address-text';
import { NOT_ASKED, type Resolution } from './function-locator';
import './address-link.css';

export default function AddressLink(props: {
  address: CodeAddress;
  /** Another view of it, for when the database has no page. */
  fallback?: { title: string; open(from: HTMLElement): void };
}): JSX.Element {
  const links = useContext(AddressLinksContext);
  const [resolution, setResolution] = createSignal<Resolution>(NOT_ASKED);
  const [copied, setCopied] = createSignal(false);
  createEffect(() => {
    // an answer about the address shown before is not shown for this one
    let current = true;
    onCleanup(() => (current = false));
    setCopied(false);
    setResolution(NOT_ASKED);
    links?.resolve(props.address, (next) => current && setResolution(next));
  });
  const at = () => {
    const now = resolution();
    return now.state === 'found' ? now.at : undefined;
  };
  /** The other view stands in only once it is known that there is no page. */
  const standIn = () => (resolution().state === 'asking' ? undefined : props.fallback);
  /** Why there is no link, for the title of the text. */
  const why = () => {
    const { state } = resolution();
    if (state === 'unknown') return ' · no function here';
    return state === 'no-database' ? ' · no firmware database' : '';
  };
  const hex = () => hexAddress(props.address);
  const text = () => addressText(props.address, at());
  const key = () => `${props.address.cpu}:${props.address.addr}`;
  async function copy() {
    try {
      await navigator.clipboard.writeText(hex());
      setCopied(true);
    } catch {
      /* the clipboard may be blocked; the address is in the title */
    }
  }
  return (
    <span class="address">
      <Show when={props.address.label}>
        <span class="address-label">{props.address.label}</span>
      </Show>
      <Show
        when={at()}
        fallback={
          <Show
            when={standIn()}
            fallback={
              <span class="address-text" title={`${text()} · ${hex()}${why()}`}>
                {text()}
              </span>
            }
          >
            {(other) => (
              <button
                type="button"
                class="address-open"
                data-link={key()}
                title={`${other().title} · ${hex()}`}
                onClick={(event) => other().open(event.currentTarget)}
              >
                {text()}
              </button>
            )}
          </Show>
        }
      >
        {(found) => (
          <button
            type="button"
            class="address-open"
            data-link={key()}
            title={`Open ${text()} · ${hex()}`}
            onClick={(event) => links?.openFunction(found(), event.currentTarget)}
          >
            {text()}
          </button>
        )}
      </Show>
      <button
        type="button"
        class="address-copy"
        aria-label={`Copy address ${hex()}`}
        title={copied() ? 'Copied' : `Copy ${hex()}`}
        onClick={() => void copy()}
      >
        {copied() ? '✓' : '⧉'}
      </button>
    </span>
  );
}
