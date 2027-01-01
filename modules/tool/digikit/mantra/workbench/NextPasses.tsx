import { For, Show } from 'solid-js';
import { ErrorLine } from '@digi/module-ui/ui';
import StepCells from './StepCells';
import type { MantraStore } from './mantra-store';
import { NO_TRIGS, passName, passText, rowsOf, stepsIn } from './steps';

/** The next passes of the selected track as rows of steps, "Now" first. A long pass wraps at each bar. */
export default function NextPasses(props: { store: MantraStore; why: string | undefined }) {
  const why = () => props.why ?? props.store.trigsNote();
  return (
    <section class="mt-passes" aria-labelledby="mt-passes-title">
      <h3 class="mt-title" id="mt-passes-title">
        Next passes
      </h3>
      <Show
        when={!why() && props.store.passes()}
        fallback={
          <p class="mt-hint" role="status">
            {why() ?? 'Waiting for the sequencer to start a pass.'}
          </p>
        }
      >
        {(passes) => (
          <Show
            when={stepsIn(passes().trigs, passes().length).length > 0}
            fallback={
              <p class="mt-hint" role="status">
                {NO_TRIGS}
              </p>
            }
          >
            <p class="mt-hint">Each row is one run through the track. Filled steps play, outlined steps rest, dark steps have no trig or a muted one.</p>
            <Show when={passes().failure}>{(failure) => <ErrorLine message={failure()} />}</Show>
            <ol class="mt-pass-list">
              <For each={passes().masks}>
                {(mask, index) => (
                  <li class="mt-pass" classList={{ now: index() === 0 }}>
                    <span class="mt-pass-name">{passName(index())}</span>
                    <span class="mt-pass-rows" role="img" aria-label={passText(passName(index()), mask, passes().trigs, passes().length)}>
                      <For each={rowsOf(passes().length)}>{(steps) => <StepCells steps={steps} mask={mask} trigs={passes().trigs} />}</For>
                    </span>
                  </li>
                )}
              </For>
            </ol>
          </Show>
        )}
      </Show>
    </section>
  );
}
