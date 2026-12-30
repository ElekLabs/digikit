import { For, Show, createEffect, on, onCleanup } from 'solid-js';
import { ErrorLine, Select, SettingRow, Slider } from '@digi/module-ui/ui';
import type { Param } from './gen/mantra_pb.js';
import type { MantraStore, Notice } from './mantra-store';

/** One parameter of the track's generator, built from its declaration: a number within its range (a kind 2 number up to the length of this track), or a choice. */
export default function ParamRow(props: { store: MantraStore; track: number; index: number; param: Param; value: number; notice: Notice | undefined }) {
  // The pointer is down on the slider: the device's values do not replace the edit until it lets go. The hold is this row's and never outlives it: it is given back when the pointer ends or is cancelled, when
  // the slider loses focus, when the row shows another track and when the row goes away (another generator, another page).
  let heldTrack: number | undefined;
  const grab = () => {
    if (heldTrack !== undefined) return;
    heldTrack = props.track;
    props.store.hold(heldTrack);
  };
  const drop = () => {
    if (heldTrack === undefined) return;
    const track = heldTrack;
    heldTrack = undefined;
    props.store.release(track);
  };
  createEffect(
    on(
      () => props.track,
      (track, was) => {
        if (track !== was) drop();
      },
      { defer: true },
    ),
  );
  onCleanup(drop);
  // the generator holds a value to the track's length; the stored value is kept as written, so a longer track gets it back
  const max = () => (props.param.kind === 2 ? Math.min(props.param.max, props.store.length(props.track)) : props.param.max);
  const note = () => (props.notice?.field === props.index ? props.notice : undefined);
  return (
    <SettingRow
      label={props.param.label}
      description={
        <Show when={note()}>
          {(n) => <ErrorLine message={n().text} tone={n().kind === 'error' ? 'error' : 'muted'} />}
        </Show>
      }
    >
      <Show
        when={props.param.kind === 1}
        fallback={
          <Slider
            aria-label={props.param.label}
            min={props.param.min}
            max={max()}
            value={Math.min(props.value, max())}
            onPointerDown={grab}
            onPointerUp={drop}
            onPointerCancel={drop}
            onBlur={drop}
            onChange={drop}
            onInput={(event) => props.store.setValue(props.track, props.index, event.currentTarget.valueAsNumber)}
          />
        }
      >
        <Select
          aria-label={props.param.label}
          onChange={(event) => props.store.setValue(props.track, props.index, Number(event.currentTarget.value))}
        >
          <For each={props.param.choices}>
            {(choice, i) => (
              <option value={i()} selected={props.value === i()}>
                {choice}
              </option>
            )}
          </For>
        </Select>
      </Show>
    </SettingRow>
  );
}
