// The parameter, the function that loads it, the functions seen to work state out from it in order of time, and the
// sound. Arrows mean order, and only the first one, to a load, means the frame.
import { For, Show, type JSX } from 'solid-js';
import type { FirmwarePath } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './exploration';
import FirstSeen from './FirstSeen';
import { fullTitle, functionTitle } from './function-name';
import { RESPONSE } from './parameter-text';
import { processorName } from './processor-name';

const roles = { reads: 'Reads', ...RESPONSE };

export default function ParameterPath(props: {
  path: FirmwarePath;
  /** The entry of the page's function, on a function page. */
  here?: number;
  open(item: ExploreItem): void;
}): JSX.Element {
  return (
    <>
      <ol class="explore-path" aria-label="Parameter path">
        <li>
          <button
            type="button"
            class="explore-step"
            onClick={() => props.open({ kind: 'parameter', id: props.path.parameter.id })}
          >
            <span>{props.path.parameter.page} page</span>
            <small>{processorName.coldfire}</small>
          </button>
        </li>
        <For each={props.path.steps}>
          {(step) => {
            const body = (note: string) => (
              <>
                <span class="explore-step-name" title={fullTitle(step)}>
                  {functionTitle(step)}
                </span>
                <small>{note}</small>
                <FirstSeen ms={step.firstMs} />
              </>
            );
            return (
              <li>
                <span class="explore-arrow">{step.role === 'reads' ? '→ frame →' : '→'}</span>
                <Show
                  when={step.entry !== props.here}
                  fallback={
                    <span class="explore-step here" aria-current="step">
                      {body('this function')}
                    </span>
                  }
                >
                  <button
                    type="button"
                    class="explore-step"
                    onClick={() =>
                      props.open({ kind: 'function', cpu: step.cpu, entry: step.entry, via: props.path.parameter.id })
                    }
                  >
                    {body(roles[step.role])}
                  </button>
                </Show>
              </li>
            );
          }}
        </For>
        <Show when={props.path.more}>
          <li>
            <span class="explore-arrow">{props.path.more} more</span>
          </li>
        </Show>
        <Show when={props.path.sound}>
          <li>
            <span class="explore-arrow">→</span>
            <span class="explore-step">Sound</span>
          </li>
        </Show>
      </ol>
      <Show when={props.path.tests}>
        <p class="explore-muted">{props.path.tests === 1 ? '1 emulator test' : `${props.path.tests} emulator tests`}</p>
      </Show>
    </>
  );
}
