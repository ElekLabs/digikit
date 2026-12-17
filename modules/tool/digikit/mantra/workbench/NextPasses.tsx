import { For, Show } from 'solid-js';
import StepCells from './StepCells';
import type { MantraStore } from './mantra-store';
import { passName, passText, rowsOf } from './steps';

/** The next passes of the selected track as rows of steps, "Now" first. A pass longer than a bar wraps at each bar so every step stays the same size and the beats line up from pass to pass. */
export default function NextPasses(props: { store: MantraStore; why: string | undefined }) {
  return (
    <section class="mt-passes" aria-labelledby="mt-passes-title">
      <h3 class="mt-title" id="mt-passes-title">
        Next passes
      </h3>
      <Show
        when={props.store.passes()}
        fallback={
          <p class="mt-hint" role="status">
            {props.why ?? 'Waiting for the sequencer to start a pass.'}
          </p>
        }
      >
        {(passes) => (
          <>
            <p class="mt-hint">Each row is one run through the track. Lit steps play, dark steps rest.</p>
            <ol class="mt-pass-list">
              <For each={passes().masks}>
                {(mask, index) => (
                  <li class="mt-pass" classList={{ now: index() === 0 }}>
                    <span class="mt-pass-name">{passName(index())}</span>
                    <span class="mt-pass-rows" role="img" aria-label={passText(passName(index()), mask, passes().length)}>
                      <For each={rowsOf(passes().length)}>{(steps) => <StepCells steps={steps} mask={mask} />}</For>
                    </span>
                  </li>
                )}
              </For>
            </ol>
          </>
        )}
      </Show>
    </section>
  );
}
