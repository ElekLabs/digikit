import { For, Show, createMemo } from 'solid-js';
import { useQuery, type ModulePageProps } from '@digi/module-ui';
import { Button, ErrorLine, SettingsGroup, SettingsList } from '@digi/module-ui/ui';
import { Mappings, type Mapping } from './gen/midi_mappings_pb.js';
import LearnCard from './LearnCard';
import MappingRow from './MappingRow';
import { errorText, identityOf, trackGroups } from './mapping-text';
import { readMappings, type MappingList } from './read-mappings';
import './midi-mappings.css';

/** The MIDI mappings of the instrument by track, and LEARN. */
export default function Panel(props: ModulePageProps) {
  // oxlint-disable-next-line solid/reactivity -- the client belongs to the page and does not change while it is open
  const service = props.client.service(Mappings);
  const list = useQuery(() => readMappings(service));

  // a later read that fails keeps what is shown
  const read = createMemo<MappingList | undefined>((last) => {
    const out = list();
    return out?.ok ? out.value : last;
  });
  const mappings = (): Mapping[] | undefined => read()?.mappings;
  const failure = () => {
    const out = list();
    return out && !out.ok ? errorText(out.error) : '';
  };
  const bySlot = createMemo(() => new Map(mappings()?.map((mapping) => [mapping.slot, mapping])));
  const groups = createMemo(() => {
    const now = read();
    return now ? trackGroups(now.mappings, now.fxTrack) : [];
  });

  return (
    <div class="mm-page">
      <Show when={list.lost()}>
        <ErrorLine message="The instrument stopped answering. The page keeps trying." />
      </Show>
      <LearnCard service={service} lost={list.lost()} />
      <Show
        when={mappings()}
        fallback={
          <div class="mm-wait">
            <Show when={failure()} fallback={<p role="status">Reading the mappings…</p>}>
              <ErrorLine message={failure()} />
              <Button onClick={() => list.refresh()}>Try again</Button>
            </Show>
          </div>
        }
      >
        <Show when={groups().length} fallback={<p class="mm-empty">No mappings.</p>}>
          <For each={groups().map((group) => group.title)}>
            {(title) => (
              <SettingsGroup title={title}>
                <SettingsList aria-label={title}>
                  <For each={groups().find((group) => group.title === title)?.slots}>
                    {(slot) => (
                      // the row stays while its slot holds the same mapping: an open form keeps what the user typed
                      <Show when={bySlot().get(slot)}>
                        {(mapping) => (
                          <Show when={identityOf(mapping())} keyed>
                            {(_identity) => <MappingRow service={service} mapping={mapping()} lost={list.lost()} />}
                          </Show>
                        )}
                      </Show>
                    )}
                  </For>
                </SettingsList>
              </SettingsGroup>
            )}
          </For>
        </Show>
      </Show>
    </div>
  );
}
