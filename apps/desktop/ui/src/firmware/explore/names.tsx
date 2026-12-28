// How a function is named on the Explore tab: its title, and the badge that says where the name comes from.
import { Show, type JSX } from 'solid-js';
import type { FirmwareCpu, FirmwareFunctionRef } from '@digi/workbench-core/host/firmware-index.ts';

export const processorName: Record<FirmwareCpu, string> = { sharc: 'DSP', coldfire: 'Main processor' };

/** A rule describes what code looks like, so it is no name; a `~` marks a guess, which the badge already says. */
export function functionTitle(of: FirmwareFunctionRef): string {
  const name = of.nameSource === 'rule' ? undefined : of.name?.replace(/^~\s*/, '');
  return name ?? `FUN_${of.entry.toString(16)}`;
}

/** When a change was first seen. */
export function FirstSeen(props: { ms: number | null }): JSX.Element {
  return (
    <Show when={props.ms !== null}>
      <span class="explore-ms">{props.ms} ms</span>
    </Show>
  );
}

export function SourceBadge(props: { of: FirmwareFunctionRef }): JSX.Element {
  return (
    <Show when={props.of.nameSource}>
      {(source) => (
        <span class="explore-badge" data-source={source()}>
          {source() === 'rule' && props.of.name ? `rule: ${props.of.name}` : source()}
        </span>
      )}
    </Show>
  );
}
