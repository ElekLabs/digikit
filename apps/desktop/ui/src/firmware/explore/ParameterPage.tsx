import { For, Show, type JSX } from 'solid-js';
import type { FirmwareParameter } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './model';
import { SourceBadge, functionTitle } from './names';

export default function ParameterPage(props: { of: FirmwareParameter; open(item: ExploreItem): void }): JSX.Element {
  return (
    <>
      <header>
        <h2>
          {props.of.page} · {props.of.name}
        </h2>
        <p class="explore-meta">
          {['Parameter', `per ${props.of.scope}`, props.of.short, props.of.alias].filter(Boolean).join(' · ')}
        </p>
      </header>
      <dl class="explore-facts">
        <dt>Read by</dt>
        <dd>
          <ul class="explore-values">
            <For each={props.of.readers}>
              {(reader) => (
                <li>
                  <button
                    type="button"
                    class="explore-link"
                    onClick={() => props.open({ kind: 'function', cpu: reader.cpu, entry: reader.entry })}
                  >
                    {functionTitle(reader)}
                  </button>{' '}
                  <SourceBadge of={reader} />
                </li>
              )}
            </For>
            <Show when={!props.of.readers.length}>
              <li class="explore-muted">{props.of.readersNote ?? 'no function found'}</li>
            </Show>
          </ul>
        </dd>
      </dl>
    </>
  );
}
