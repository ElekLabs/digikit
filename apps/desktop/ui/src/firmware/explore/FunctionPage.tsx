// One function: what leads to it, what it reads and calls, what it costs and how we know. Unknown stays visible.
import { For, Show, type JSX } from 'solid-js';
import type {
  FirmwareFunction,
  FirmwareFunctionRef,
  FirmwareLinks,
  FirmwareParameterRef,
} from '@digi/workbench-core/host/firmware-index.ts';
import { deviceNameOf } from '@digi/workbench-core/data/device-profiles.ts';
import type { ExploreItem } from './model';
import { SourceBadge, functionTitle, processorName } from './names';

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export default function FunctionPage(props: {
  of: FirmwareFunction;
  open(item: ExploreItem): void;
  /** Opens the paired function; none when the release is not configured. */
  openPair?: () => void;
}): JSX.Element {
  const of = () => props.of;
  const FunctionLink = (link: { to: FirmwareFunctionRef; places?: number }) => (
    <button
      type="button"
      class="explore-link"
      onClick={() => props.open({ kind: 'function', cpu: link.to.cpu, entry: link.to.entry })}
    >
      {functionTitle(link.to)}
      {link.places ? `, ${count(link.places, 'place')}` : ''}
    </button>
  );
  const ParameterLink = (link: { to: FirmwareParameterRef }) => (
    <button type="button" class="explore-link" onClick={() => props.open({ kind: 'parameter', id: link.to.id })}>
      {link.to.page} · {link.to.name}
    </button>
  );
  /** `places`: from how many places on a link says so. */
  const Linked = (list: { links: FirmwareLinks; extra: string[]; places: number }) => (
    <ul class="explore-values">
      <For each={list.links.functions}>
        {(link) => (
          <li>
            <FunctionLink to={link} places={link.sites >= list.places ? link.sites : undefined} />
          </li>
        )}
      </For>
      <Show when={list.links.more}>
        <li>and {count(list.links.more, 'other function')}</li>
      </Show>
      <For each={list.extra}>{(line) => <li class="explore-unknown">{line}</li>}</For>
      <Show when={!list.links.functions.length && !list.extra.length}>
        <li class="explore-muted">none found</li>
      </Show>
    </ul>
  );
  const callersExtra = () =>
    of().callersOutside ? [`${count(of().callersOutside, 'place')} outside known functions`] : [];
  const calleesExtra = () => [
    ...of().outside.map(
      (to) => `${to.jump ? 'jump' : 'call'} to 0x${to.address.toString(16)}, outside known functions`,
    ),
    ...(of().unknownCalls ? [`${count(of().unknownCalls, 'call')} with unknown target`] : []),
    ...(of().unknownJumps ? [`${count(of().unknownJumps, 'jump')} with unknown target`] : []),
  ];

  return (
    <>
      <header>
        <h2>
          {functionTitle(of())} <SourceBadge of={of()} />
        </h2>
        <p class="explore-meta">
          {processorName[of().cpu]} · 0x{of().entry.toString(16)}
          <Show when={of().insns !== null}> · {count(of().insns!, 'instruction')}</Show>
          <Show when={of().role}> · {of().role}</Show>
        </p>
        <Show when={of().text}>
          <p class="explore-text">{of().text}</p>
        </Show>
      </header>
      <Show when={of().path}>
        {(path) => (
          <ol class="explore-path" aria-label="Path from the parameter">
            <li>
              <button
                type="button"
                class="explore-step"
                onClick={() => props.open({ kind: 'parameter', id: path().parameter.id })}
              >
                <span>{path().parameter.page} page</span>
                <small>main processor</small>
              </button>
              <span class="explore-arrow">→ frame →</span>
            </li>
            <For each={path().functions}>
              {(step, index) => (
                <li>
                  <Show
                    when={step.entry !== of().entry}
                    fallback={
                      <span class="explore-step here" aria-current="step">
                        <span>{functionTitle(step)}</span>
                        <small>this function</small>
                      </span>
                    }
                  >
                    <button
                      type="button"
                      class="explore-step"
                      onClick={() => props.open({ kind: 'function', cpu: step.cpu, entry: step.entry })}
                    >
                      <span>{functionTitle(step)}</span>
                      <small>{step.entry.toString(16)}</small>
                    </button>
                  </Show>
                  <Show when={index() < path().functions.length - 1}>
                    <span class="explore-arrow">→</span>
                  </Show>
                </li>
              )}
            </For>
          </ol>
        )}
      </Show>
      <dl class="explore-facts">
        <dt>Reads</dt>
        <dd>
          <ul class="explore-values">
            <For each={of().reads}>
              {(read) => (
                <li>
                  <ParameterLink to={read} />
                </li>
              )}
            </For>
            <Show when={!of().reads.length}>
              <li class="explore-muted">{of().readsNote ?? 'no parameter found'}</li>
            </Show>
          </ul>
        </dd>
        <dt>Called by</dt>
        <dd>
          <Linked links={of().callers} extra={callersExtra()} places={1} />
        </dd>
        <dt>Calls</dt>
        <dd>
          <Linked links={of().callees} extra={calleesExtra()} places={2} />
          <Show when={of().callsNote}>
            <p class="explore-muted">{of().callsNote}</p>
          </Show>
        </dd>
        <dt>Cost</dt>
        <dd>
          <Show when={of().cost !== null} fallback={<span class="explore-muted">not known: {of().costNote}</span>}>
            {count(of().cost!, 'instruction')} per call, in its own code (estimate)
          </Show>
        </dd>
        <dt>{of().pair ? deviceNameOf(of().pair!.release.split('-')[0]!) : 'Other device'}</dt>
        <dd>
          <Show
            when={of().pair}
            fallback={<span class="explore-muted">{of().pairNote ?? 'no paired function found'}</span>}
          >
            {(pair) => (
              <Show when={props.openPair} fallback={`0x${pair().entry.toString(16)} in ${pair().release}`}>
                <button type="button" class="explore-link" onClick={() => props.openPair?.()}>
                  matching function →
                </button>
              </Show>
            )}
          </Show>
        </dd>
        <dt>How we know</dt>
        <dd>
          <ul class="explore-values explore-evidence">
            <For each={of().evidence}>
              {(evidence) => (
                <li>
                  {evidence.text}{' '}
                  <span class="explore-muted">
                    {evidence.kind} · {evidence.ref}
                  </span>
                </li>
              )}
            </For>
            <For each={of().reads}>
              {(read) => (
                <li>
                  {read.name}: {read.how}
                </li>
              )}
            </For>
            <Show when={!of().evidence.length && !of().reads.length}>
              <li class="explore-muted">nothing recorded</li>
            </Show>
          </ul>
        </dd>
      </dl>
    </>
  );
}
