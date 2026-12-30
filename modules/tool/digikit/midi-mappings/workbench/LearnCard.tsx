import { For, createSignal, onCleanup } from 'solid-js';
import { useQuery } from '@digi/module-ui';
import { Button, ErrorLine, SettingRow, SettingsGroup, SettingsList } from '@digi/module-ui/ui';
import { Stage } from './gen/midi_mappings_pb.js';
import { errorText, learnText, writeFailure } from './mapping-text';
import type { MappingsService } from './midi-mappings-service';

/** LEARN: its start and stop, and the step that the device is at. */
export default function LearnCard(props: { service: MappingsService; lost: boolean }) {
  // oxlint-disable-next-line solid/reactivity -- the client belongs to the page and does not change while it is open
  const service = props.service;
  const learn = useQuery(() => service.learn({}));
  const [failed, setFailed] = createSignal('');
  let open = true;
  onCleanup(() => {
    open = false;
  });

  const state = () => {
    const out = learn();
    return out?.ok ? out.value : undefined;
  };
  const on = () => !!state() && state()!.stage !== Stage.OFF;
  const lines = () => (state() ? learnText(state()!) : []);
  const failure = () => {
    const out = learn();
    return failed() || (out && !out.ok ? errorText(out.error) : '');
  };

  async function toggle() {
    setFailed('');
    const out = on() ? await service.learnStop({}) : await service.learnStart({});
    if (open) setFailed(writeFailure(out));
  }

  return (
    <SettingsGroup title="Learn">
      <SettingsList aria-label="Learn">
        <SettingRow
          as="div"
          label="Map a knob to a control"
          description={
            <span role="status">
              <For each={lines()} fallback="Press Learn, then press a knob on the instrument and move a control.">
                {(line) => <span class="mm-line">{line}</span>}
              </For>
            </span>
          }
        >
          <Button variant={on() ? 'default' : 'primary'} disabled={!state() || props.lost} onClick={() => void toggle()}>
            {on() ? 'Stop' : 'Learn'}
          </Button>
        </SettingRow>
      </SettingsList>
      <ErrorLine message={failure()} />
    </SettingsGroup>
  );
}
