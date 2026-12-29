// The code addresses of a log entry as links: the first one with the row closed, all of them with it open.
import { For, Show, type JSX } from 'solid-js';
import type { CodeAddress } from '@digi/dk-session/code-address';
import AddressLink from '../address/AddressLink';

export default function LogAddresses(props: { addresses: CodeAddress[]; all: boolean }): JSX.Element {
  return (
    <div class="log-addresses">
      <For each={props.all ? props.addresses : props.addresses.slice(0, 1)}>
        {(address) => <AddressLink address={address} />}
      </For>
      <Show when={props.addresses.some((address) => address.saved)}>
        <span class="log-saved">saved before this start</span>
      </Show>
    </div>
  );
}
