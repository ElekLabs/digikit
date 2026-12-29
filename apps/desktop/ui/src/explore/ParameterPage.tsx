// One parameter: how it reaches the sound, who loads it, who calculates from it and whose signal it changes.
import { Show, type JSX } from 'solid-js';
import type { FirmwareFunctionRef, FirmwareParameter } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './exploration';
import FirstSeen from './FirstSeen';
import FoldedList from './FoldedList';
import ParameterPath from './ParameterPath';
import { NO_LOAD, NO_RESPONSE, RESPONSE } from './parameter-text';
import { SourceBadge, fullTitle, functionTitle } from './function-name';

export default function ParameterPage(props: { of: FirmwareParameter; open(item: ExploreItem): void }): JSX.Element {
  const Functions = (list: { found: (FirmwareFunctionRef & { firstMs?: number | null })[]; none: string }) => (
    <Show when={list.found.length} fallback={<span class="explore-muted">{list.none}</span>}>
      <FoldedList items={list.found}>
        {(found) => (
          <>
            <button
              type="button"
              class="explore-link"
              title={fullTitle(found)}
              onClick={() => props.open({ kind: 'function', cpu: found.cpu, entry: found.entry, via: props.of.id })}
            >
              {functionTitle(found)}
            </button>{' '}
            <SourceBadge of={found} /> <FirstSeen ms={found.firstMs ?? null} />
          </>
        )}
      </FoldedList>
    </Show>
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
      <Show when={props.of.path}>{(path) => <ParameterPath path={path()} open={props.open} />}</Show>
      <dl class="explore-facts">
        <dt>Read by</dt>
        <dd>
          <Functions found={props.of.readers} none={props.of.readersNote ?? NO_LOAD} />
        </dd>
        <dt>{RESPONSE.derives}</dt>
        <dd>
          <Functions found={props.of.derives} none={props.of.respondsNote ?? NO_RESPONSE} />
        </dd>
        <dt>{RESPONSE.signal}</dt>
        <dd>
          <Functions found={props.of.signal} none={props.of.respondsNote ?? NO_RESPONSE} />
        </dd>
      </dl>
    </>
  );
}
