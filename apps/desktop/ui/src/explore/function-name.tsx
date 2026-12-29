// How a function is named on the Explore page: its title, and the badge that says where the name comes from.
import { Show, type JSX } from 'solid-js';
import type { FirmwareFunctionRef } from '@digi/workbench-core/host/firmware-index.ts';
import { deviceNameOf } from '@digi/workbench-core/data/device-profiles.ts';

/** `~` marks a guess: a name that is one, and every label, which only says what the code looks like. */
export function functionTitle(of: Pick<FirmwareFunctionRef, 'entry' | 'name' | 'label' | 'mark'>): string {
  if (of.name) return of.mark === 'guess' ? `~${of.name}` : of.name;
  return of.label ? `~${of.label}` : `FUN_${of.entry.toString(16)}`;
}

/** Where the name comes from, and from which device when it was taken from another image. */
export function sourceText(of: FirmwareFunctionRef): string | undefined {
  if (!of.nameSource) return;
  const from = of.carriedFrom;
  return from ? `${of.nameSource} from ${deviceNameOf(from.device)} OS ${from.firmware}` : of.nameSource;
}

export function SourceBadge(props: { of: FirmwareFunctionRef }): JSX.Element {
  return (
    <Show when={sourceText(props.of)}>
      {(text) => (
        <span class="explore-badge" data-source={props.of.nameSource}>
          {text()}
        </span>
      )}
    </Show>
  );
}
