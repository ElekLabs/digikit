import { For, Show, type JSX } from 'solid-js';
import type { FirmwareFunctionRef, FirmwareParameter } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './exploration';
import FirstSeen from './FirstSeen';
import { SourceBadge, functionTitle } from './function-name';

export default function ParameterPage(props: { of: FirmwareParameter; open(item: ExploreItem): void }): JSX.Element {
  const unobserved = () => props.of.respondsNote ?? 'nothing observed';
  const Functions = (functions: { list: (FirmwareFunctionRef & { firstMs?: number | null })[]; none: string }) => (
    <ul class="explore-values">
      <For each={functions.list}>
        {(found) => (
          <li>
            <button
              type="button"
              class="explore-link"
              onClick={() => props.open({ kind: 'function', cpu: found.cpu, entry: found.entry })}
            >
              {functionTitle(found)}
            </button>{' '}
            <SourceBadge of={found} /> <FirstSeen ms={found.firstMs ?? null} />
          </li>
        )}
      </For>
      <Show when={!functions.list.length}>
        <li class="explore-muted">{functions.none}</li>
      </Show>
    </ul>
  );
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
          <Functions list={props.of.readers} none={props.of.readersNote ?? 'no function found'} />
        </dd>
        <dt>Works it out</dt>
        <dd>
          <Functions list={props.of.derives} none={unobserved()} />
        </dd>
        <dt>Changes the sound</dt>
        <dd>
          <Show when={props.of.signal.length} fallback={<span class="explore-muted">{unobserved()}</span>}>
            <details class="explore-more">
              <summary>
                {props.of.signal.length} {props.of.signal.length === 1 ? 'function' : 'functions'}
              </summary>
              <Functions list={props.of.signal} none="" />
            </details>
          </Show>
        </dd>
      </dl>
    </>
  );
}
