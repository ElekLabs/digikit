import { For, Show } from 'solid-js';
import { Button, Select } from '@digi/module-ui/ui';
import type { TargetTestRun } from './target-test';

/** Which script the test runs: a module's own, an opened file or the default send test. */
export default function ScriptPicker(props: { test: TargetTestRun }) {
  let input!: HTMLInputElement;
  const locked = () => props.test.session.busy() || props.test.phase() === 'reading';
  return (
    <>
      <div class="dsp-actions dsp-run">
        <Show when={props.test.scripts().length || props.test.opened()}>
          <span>Script</span>
          <Select
            aria-label="Script"
            value={props.test.selected()}
            disabled={locked()}
            onChange={(event) => props.test.select(event.currentTarget.value)}
          >
            <For each={props.test.scripts()}>
              {(script, index) => (
                <option value={index()} selected={props.test.selected() === String(index())}>
                  {script.name}
                </option>
              )}
            </For>
            <Show
              when={props.test.opened()}
              fallback={
                <option value="file" disabled selected={props.test.selected() === 'file'}>
                  Choose a script
                </option>
              }
            >
              {(script) => (
                <option value="file" selected={props.test.selected() === 'file'}>
                  {script().name}
                </option>
              )}
            </Show>
          </Select>
        </Show>
        <input
          ref={input}
          type="file"
          accept=".toml"
          hidden
          onChange={(event) => {
            const file = event.currentTarget.files?.[0];
            event.currentTarget.value = '';
            if (file) void props.test.open(file);
          }}
        />
        <Button disabled={locked()} onClick={() => input.click()}>
          Open Script…
        </Button>
      </div>
      <Show when={props.test.scenario() && props.test.selected() !== 'file' && !props.test.scripts().length}>
        <p>Script: default Track 1 send.</p>
      </Show>
      <Show when={props.test.listing() || props.test.phase() === 'reading'}>
        <p role="status">
          {props.test.phase() === 'reading' ? 'Opening target script…' : 'Finding module target scripts…'}
        </p>
      </Show>
      <Show when={props.test.listError()}>
        {(reason) => (
          <p class="dsp-fail" role="alert">
            {reason()}
          </p>
        )}
      </Show>
    </>
  );
}
