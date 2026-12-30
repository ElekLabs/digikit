import { Show } from 'solid-js';
import { useQuery, type ModulePageProps, type QueryError } from '@digi/module-ui';
import { SettingRow, SettingsGroup, SettingValue } from '@digi/module-ui/ui';
import { schema } from './gen/settings';
import { SettingsA } from './gen/settings_a_pb.js';

const reason = (error: QueryError) =>
  error.kind === 'busy' || error.kind === 'timeout'
    ? 'The device did not answer. Open the page again.'
    : error.kind === 'unavailable'
      ? 'The module is not available.'
      : `The module could not answer (${error.kind}).`;

export default function Panel(props: ModulePageProps) {
  // oxlint-disable-next-line solid/reactivity -- the client belongs to the page and does not change while it is open
  const { client } = props;
  const settings = client.settings(schema);
  const service = client.service(SettingsA);
  // each is what the device has, for as long as the page is open
  const boot = useQuery(() => settings.get('boot'));
  const atInit = useQuery(() => service.bootAtInit({}));
  const reading = () => {
    const read = boot();
    if (!read?.ok) return undefined;
    return { value: read.unset ? undefined : String(read.value) };
  };
  const init = () => {
    const result = atInit();
    if (!result) return undefined;
    return result.ok ? { value: result.value.present ? result.value.value : undefined } : { error: reason(result.error) };
  };
  return (
    <SettingsGroup title="Boot value" note="Changes to Boot value take effect the next time the module starts.">
      <Show when={reading()}>
        {(read) => (
          <SettingRow as="div" label="Boot value now">
            <SettingValue value={read().value} />
          </SettingRow>
        )}
      </Show>
      <Show when={init()}>
        {(result) => (
          <SettingRow as="div" label="Boot value at init">
            <SettingValue value={'error' in result() ? result().error : result().value} />
          </SettingRow>
        )}
      </Show>
    </SettingsGroup>
  );
}
