// What the live measurement says of the function whose page is open: whether it ran, its share of the time,
// and how often it was called and from where.
import { For, Show, type JSX } from 'solid-js';
import { ranIn, type LiveCalls } from '@digi/workbench-core/live/live-window.ts';
import type { FirmwareFunction } from '@digi/workbench-core/host/firmware-index.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import type { ExploreItem } from '../exploration';
import { processorName } from '../processor-name';
import { fullTitle, functionTitle } from '../function-name';
import type { Running } from './running';

const RAN = {
  ran: 'Ran in the last second.',
  'not-run': 'Did not run in the last second.',
  unknown: 'Not known: the measurement cannot say.',
};

export default function RunningFacts(props: {
  running: Running;
  of: FirmwareFunction;
  release: string;
  open(item: ExploreItem): void;
}): JSX.Element {
  const id = () => ({ release: props.release, cpu: props.of.cpu, entry: props.of.entry });
  const window = () => props.running.window();
  const share = () => window()?.functions.find((of) => functionKey(of.id) === functionKey(id()))?.share;
  const calls = () => {
    const found = window()?.calls;
    return props.of.cpu === 'coldfire' && found?.entry === props.of.entry ? found : undefined;
  };
  const Caller = (caller: { of: LiveCalls['callers'][number] }) => {
    const unit = () => caller.of.unit;
    const linked = () => {
      const found = unit();
      return found.kind === 'function' ? found.ref : undefined;
    };
    const named = () => {
      const found = unit();
      return found.kind === 'module' ? found.name : found.kind === 'unknown' ? `0x${found.address.toString(16)}` : '';
    };
    return (
      <li>
        <Show when={linked()} fallback={named()}>
          {(ref) => (
            <button
              type="button"
              class="explore-link"
              title={fullTitle(ref())}
              onClick={() => props.open({ kind: 'function', cpu: ref().cpu, entry: ref().entry })}
            >
              {functionTitle(ref())}
            </button>
          )}
        </Show>
        {` · ${caller.of.calls}`}
      </li>
    );
  };
  return (
    <>
      <dt>Running</dt>
      <dd>
        <Show
          when={props.running.cpus()?.includes(props.of.cpu) ?? true}
          fallback={<span class="explore-muted">The {processorName[props.of.cpu]} is not measured yet.</span>}
        >
          <Show
            when={window()}
            fallback={
              <span class="explore-muted">
                {props.running.elsewhere() ? 'Not known: the target runs another release.' : 'Measuring…'}
              </span>
            }
          >
            {(found) => <p>{RAN[ranIn(found(), id())]}</p>}
          </Show>
          <Show when={share() !== undefined}>
            <p>{(share()! * 100).toFixed(1)} % of the instructions, in its own code (sampled)</p>
          </Show>
          <Show when={calls()}>
            {(found) => (
              <>
                <p>
                  Called {found().calls.toLocaleString('en-US')} {found().calls === 1 ? 'time' : 'times'}
                  <Show when={found().seen < found().calls}>, callers of the first {found().seen}</Show>
                </p>
                <ul class="explore-values">
                  <For each={found().callers}>{(caller) => <Caller of={caller} />}</For>
                </ul>
              </>
            )}
          </Show>
        </Show>
      </dd>
    </>
  );
}
