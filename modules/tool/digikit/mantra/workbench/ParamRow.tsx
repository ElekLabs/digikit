import { For, Show, createEffect, on, onCleanup } from 'solid-js';
import { ErrorLine, Select, SettingRow, Slider } from '@digi/module-ui/ui';
import type { Param } from './gen/mantra_pb.js';
import type { MantraStore, Notice } from './mantra-store';

/** One param of the generator: a slider or a choice. A kind 2 number ends at the track's length. */
export default function ParamRow(props: { store: MantraStore; track: number; index: number; param: Param; value: number; notice: Notice | undefined }) {
  // A held slider keeps its value against device reads. Release the hold when the pointer ends,
  // the slider loses focus, the row shows another track, or the row goes away.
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
  // the track's length limits the played value; the stored value stays for a longer track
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
