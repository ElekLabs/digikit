// Links to parameters; a long list comes in the groups of their pages.
import { For, Show, type JSX } from 'solid-js';
import type { FirmwareParameterRef } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './exploration';
import FirstSeen from './FirstSeen';
import FoldedList from './FoldedList';
import { parameterGroups } from './parameter-groups';

export default function ParameterList(props: {
  parameters: readonly (FirmwareParameterRef & { firstMs?: number | null })[];
  open(item: ExploreItem): void;
}): JSX.Element {
  return (
    <For each={parameterGroups(props.parameters)}>
      {(group) => (
        <>
          <Show when={group.page}>
            <p class="explore-subhead">
              {group.page} ({group.parameters.length})
            </p>
          </Show>
          <FoldedList items={group.parameters}>
            {(parameter) => (
              <>
                <button
                  type="button"
                  class="explore-link"
                  onClick={() => props.open({ kind: 'parameter', id: parameter.id })}
                >
                  {parameter.page} · {parameter.name}
                </button>{' '}
                <FirstSeen ms={parameter.firstMs ?? null} />
              </>
            )}
          </FoldedList>
        </>
      )}
    </For>
  );
}
