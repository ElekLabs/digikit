// What a function was seen to respond to: the parameters it works state out from, then those that change its signal.
import { Show, type JSX } from 'solid-js';
import type { FirmwareResponse } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './exploration';
import ParameterList from './ParameterList';
import { NO_RESPONSE, RESPONSE } from './parameter-text';

export default function Responses(props: {
  responses: FirmwareResponse[];
  note: string | null;
  open(item: ExploreItem): void;
}): JSX.Element {
  const of = (how: FirmwareResponse['how']) => props.responses.filter((response) => response.how === how);
  return (
    <>
      <Show when={!props.responses.length}>
        <span class="explore-muted">{props.note ?? NO_RESPONSE}</span>
      </Show>
      <Show when={of('derives').length}>
        <ParameterList parameters={of('derives')} open={props.open} />
      </Show>
      <Show when={of('signal').length}>
        <p class="explore-subhead">{RESPONSE.signal}</p>
        <ParameterList parameters={of('signal')} open={props.open} />
      </Show>
    </>
  );
}
