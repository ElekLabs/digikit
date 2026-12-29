// One function: what leads to it, what it reads and calls, what it costs and how we know. Unknown stays visible.
import { For, Show, type JSX } from 'solid-js';
import type { FirmwareFunction, FirmwareFunctionRef, FirmwareLinks } from '@digi/workbench-core/host/firmware-index.ts';
import { deviceNameOf } from '@digi/workbench-core/data/device-profiles.ts';
import type { ExploreItem } from './exploration';
import ParameterList from './ParameterList';
import ParameterPath from './ParameterPath';
import Responses from './Responses';
import { SourceBadge, fullTitle, functionTitle } from './function-name';
import { processorName } from './processor-name';

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export default function FunctionPage(props: {
  of: FirmwareFunction;
  open(item: ExploreItem): void;
  /** Opens the paired function; none when the release is not configured. */
  openPair?: () => void;
  /** What the live measurement says of it, as terms of the facts. */
  running?: JSX.Element;
}): JSX.Element {
  const of = () => props.of;
  const FunctionLink = (link: { to: FirmwareFunctionRef; places?: number }) => (
    <button
      type="button"
      class="explore-link"
      title={fullTitle(link.to)}
      onClick={() => props.open({ kind: 'function', cpu: link.to.cpu, entry: link.to.entry })}
    >
      {functionTitle(link.to)}
      {link.places ? `, ${count(link.places, 'place')}` : ''}
    </button>
  );
  /** `places`: from how many places on a link says so. */
  const Linked = (list: { links: FirmwareLinks; extra: string[]; places: number; none: string }) => (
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
        <li class="explore-muted">{list.none}</li>
      </Show>
    </ul>
  );
  // what AI wrote about the function is no source of how we know
  const aiNotes = () => of().evidence.filter((evidence) => evidence.kind === 'ai_note');
  const sources = () => of().evidence.filter((evidence) => evidence.kind !== 'ai_note');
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
        <h2 title={fullTitle(of())}>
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
      <Show when={of().path}>{(path) => <ParameterPath path={path()} here={of().entry} open={props.open} />}</Show>
      <dl class="explore-facts">
        {props.running}
        <Show when={of().reads}>
          {(reads) => (
            <>
              <dt>Reads</dt>
              <dd>
                <Show
                  when={reads().length}
                  fallback={
                    <span class="explore-muted">{of().readsNote ?? 'The function loads no parameter directly.'}</span>
                  }
                >
                  <ParameterList parameters={reads()} open={props.open} />
                </Show>
              </dd>
            </>
          )}
        </Show>
        <Show when={of().responds}>
          {(responds) => (
            <>
              <dt>Responds to</dt>
              <dd>
                <Responses responses={responds()} note={of().respondsNote} open={props.open} />
              </dd>
            </>
          )}
        </Show>
        <dt>Called by</dt>
        <dd>
          <Linked links={of().callers} extra={callersExtra()} places={1} none="No caller found." />
        </dd>
        <dt>Calls</dt>
        <dd>
          <Linked links={of().callees} extra={calleesExtra()} places={2} none="No call found." />
          <Show when={of().callsNote}>
            <p class="explore-muted">{of().callsNote}</p>
          </Show>
        </dd>
        <Show when={of().cost}>
          {(cost) => (
            <>
              <dt>Cost</dt>
              <dd>
                <Show when={cost().insns !== null} fallback={<span class="explore-muted">{cost().note}</span>}>
                  {count(cost().insns!, 'instruction')} per call, in its own code (estimate)
                </Show>
              </dd>
            </>
          )}
        </Show>
        <dt>{of().pair ? deviceNameOf(of().pair!.device) : 'Other device'}</dt>
        <dd>
          <Show
            when={of().pair}
            fallback={<span class="explore-muted">{of().pairNote ?? 'No paired function found.'}</span>}
          >
            {(pair) => (
              <Show when={props.openPair} fallback={`0x${pair().entry.toString(16)} on ${deviceNameOf(pair().device)}`}>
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
            <For each={sources()}>
              {(evidence) => (
                <li>
                  {evidence.text}{' '}
                  <span class="explore-muted">
                    {evidence.kind} · {evidence.ref}
                  </span>
                </li>
              )}
            </For>
            <For each={of().reads ?? []}>
              {(read) => (
                <li>
                  {read.name}: {read.how}
                </li>
              )}
            </For>
            <Show when={!sources().length && !of().reads?.length}>
              <li class="explore-muted">No source recorded.</li>
            </Show>
          </ul>
        </dd>
        <Show when={aiNotes().length}>
          <dt>AI note</dt>
          <dd>
            <details class="explore-more">
              <summary>Not checked</summary>
              <ul class="explore-values explore-evidence">
                <For each={aiNotes()}>
                  {(note) => (
                    <li>
                      {note.text} <span class="explore-muted">{note.ref}</span>
                    </li>
                  )}
                </For>
              </ul>
            </details>
          </dd>
        </Show>
      </dl>
    </>
  );
}
