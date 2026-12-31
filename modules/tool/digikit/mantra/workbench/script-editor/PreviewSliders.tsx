import { MAX_LIST, type ParamDecl } from '@digi/script-lang';
import { Slider } from '@digi/module-ui/ui';
import { For, Show } from 'solid-js';
import { capitalFirst } from './capital-first';
import type { PreviewSettings } from './preview-settings';

/** A slider for the track length and one for each param of the script. */
export default function PreviewSliders(props: { params: readonly ParamDecl[]; settings: PreviewSettings }) {
  return (
    <>
      <div class="mt-field">
        <span class="mt-label">Track length</span>
        <Slider
          aria-label="Track length"
          min={1}
          max={MAX_LIST}
          value={props.settings.length()}
          onInput={(event) => props.settings.setLength(Number(event.currentTarget.value))}
        />
      </div>
      {/* keyed by name, so that a compile does not replace a slider during a drag */}
      <For each={props.params.map((p) => p.name)}>
        {(name) => {
          const param = () => props.params.find((p) => p.name === name);
          return (
            <Show when={param()}>
              {(declared) => (
                <div class="mt-field">
                  <span class="mt-label">{capitalFirst(name)}</span>
                  <Slider
                    aria-label={capitalFirst(name)}
                    min={declared().min}
                    max={props.settings.largest(declared())}
                    value={props.settings.value(declared())}
                    onInput={(event) => props.settings.setValue(name, Number(event.currentTarget.value))}
                  />
                </div>
              )}
            </Show>
          );
        }}
      </For>
    </>
  );
}
