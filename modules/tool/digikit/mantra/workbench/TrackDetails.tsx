import { For, Show } from 'solid-js';
import { ErrorLine, Select, SettingRow, SettingsGroup, Switch } from '@digi/module-ui/ui';
import NextPasses from './NextPasses';
import ParamRow from './ParamRow';
import type { MantraStore, TrackView } from './mantra-store';

/** The selected track: its switch, its generator, the generator's parameters (all from the device's declaration) and the next passes. */
export default function TrackDetails(props: { store: MantraStore; view: TrackView }) {
  // oxlint-disable-next-line solid/reactivity -- the store belongs to the page and does not change while it is open
  const store = props.store;
  const generator = () => store.generator(props.view.generator);
  const notice = () => store.notice(props.view.track);
  const field = (name: 'on' | 'generator') => (notice()?.field === name ? notice() : undefined);
  const why = () => {
    if (!props.view.on) return 'Turn the track on to see what it will play.';
    if (props.view.gone) return 'This track plays as programmed, so every step plays.';
    if (props.view.blocked) return 'Another module has this track. It shows here when that module lets go.';
    return undefined;
  };
  const note = () => {
    if (props.view.gone) return 'This generator is not in this mantra. The track plays as programmed. Choose a generator to use mantra here.';
    if (props.view.on && props.view.blocked) return 'Another module has this track, so mantra waits.';
    return undefined;
  };
  const warning = (n: ReturnType<typeof field>) =>
    n ? <ErrorLine message={n.text} tone={n.kind === 'error' ? 'error' : 'muted'} /> : undefined;

  return (
    <div class="mt-details">
      <SettingsGroup title={`Track ${props.view.track + 1}`} note={note()}>
        <SettingRow label="On" description={<>Mantra picks which steps of this track play.{warning(field('on'))}</>}>
          <Switch
            aria-label="On"
            checked={props.view.on}
            onChange={(event) => store.setOn(props.view.track, event.currentTarget.checked)}
          />
        </SettingRow>
        <SettingRow label="Generator" description={<>{generator()?.description}{warning(field('generator'))}</>}>
          <Select
            aria-label="Generator"
            onChange={(event) => store.setGenerator(props.view.track, event.currentTarget.value)}
          >
            <Show when={!generator()}>
              <option value="" selected disabled>
                {props.view.gone ? 'Missing generator' : 'Choose a generator'}
              </option>
            </Show>
            <For each={store.generators()}>
              {(g) => (
                <option value={g.name} selected={g.name === props.view.generator}>
                  {g.label}
                </option>
              )}
            </For>
          </Select>
        </SettingRow>
        <Show when={generator()}>
          {(g) => (
            <Show
              when={props.view.valuesKnown}
              fallback={
                <p class="mt-hint mt-reading" role="status">
                  Reading the values…
                </p>
              }
            >
              <For each={g().params}>
                {(param, index) => (
                  <ParamRow
                    store={store}
                    track={props.view.track}
                    index={index()}
                    param={param}
                    value={props.view.values[index()] ?? param.defaultValue}
                    notice={notice()}
                  />
                )}
              </For>
            </Show>
          )}
        </Show>
      </SettingsGroup>
      <NextPasses store={store} why={why()} />
    </div>
  );
}
