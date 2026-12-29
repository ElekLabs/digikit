import { For, Show, createSignal, onCleanup } from 'solid-js';
import { Button, ErrorLine, Select, SettingRow, StatusChip, TextInput } from '@digi/module-ui/ui';
import { State, type Mapping } from './gen/midi_mappings_pb.js';
import { sourceText, stateText, writeFailure } from './mapping-text';
import type { MappingsService } from './midi-mappings-service';

export interface MappingRowProps {
  service: MappingsService;
  mapping: Mapping;
  /** The device does not answer. */
  lost: boolean;
}

const CHANNELS = Array.from({ length: 16 }, (_, channel) => channel);
const FIELDS = [
  { name: 'from', label: 'From', max: 127 },
  { name: 'to', label: 'To', max: 127 },
  { name: 'number', label: 'CC', max: 127 },
] as const;

/** One mapping: its knob, its source and range, what to know about it, and the form that changes it. */
export default function MappingRow(props: MappingRowProps) {
  /** The values of the open form; a later read of the list does not change them. */
  const [draft, setDraft] = createSignal<{ from: number; to: number; number: number; channel: number }>();
  const [failure, setFailure] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  let open = true;
  onCleanup(() => {
    open = false;
  });

  const usable = () => props.mapping.state !== State.UNUSABLE;
  const name = () => [props.mapping.owner, props.mapping.name].filter(Boolean).join(' ');
  /** The mapping as the page saw it: the device refuses a change of a slot that holds a different knob now. */
  const seen = () => ({ slot: props.mapping.slot, knob: props.mapping.knob });
  const valid = () => FIELDS.every(({ name: field, max }) => Number.isInteger(draft()![field]) && draft()![field] >= 0 && draft()![field] <= max);

  function edit() {
    const { from, to, number, channel } = props.mapping;
    setFailure('');
    setDraft({ from, to, number, channel });
  }

  async function send(request: ReturnType<MappingsService['delete']>) {
    setFailure('');
    setBusy(true);
    const out = await request;
    if (!open) return;
    setBusy(false);
    setFailure(writeFailure(out));
    if (!writeFailure(out)) setDraft(undefined);
  }

  return (
    <li class="mm-mapping">
      <SettingRow
        as="div"
        label={name()}
        description={
          <>
            <Show when={usable()}>
              <span class="mm-line">
                {sourceText(props.mapping)}, {props.mapping.from} to {props.mapping.to}
              </span>
            </Show>
          </>
        }
      >
        <div class="mm-side">
          <Show when={stateText(props.mapping.state)}>
            <StatusChip tone="warn">{stateText(props.mapping.state)}</StatusChip>
          </Show>
          <Show when={usable()}>
            <Button aria-label={`Edit ${name()}`} disabled={!!draft() || props.lost} onClick={edit}>
              Edit
            </Button>
          </Show>
          <Button
            variant="danger"
            aria-label={`Delete ${name()}`}
            disabled={busy() || props.lost}
            onClick={() => void send(props.service.delete(seen()))}
          >
            Delete
          </Button>
        </div>
      </SettingRow>
      <Show when={draft()}>
        <form
          class="mm-edit"
          onSubmit={(event) => {
            event.preventDefault();
            void send(props.service.change({ ...seen(), ...draft()! }));
          }}
        >
          <For each={FIELDS}>
            {(field) => (
              <label class="mm-field">
                <span>{field.label}</span>
                <TextInput
                  narrow
                  type="number"
                  name={field.name}
                  min={0}
                  max={field.max}
                  value={draft()![field.name]}
                  onInput={(event) => setDraft({ ...draft()!, [field.name]: event.currentTarget.valueAsNumber })}
                />
              </label>
            )}
          </For>
          <span class="mm-field">
            <span aria-hidden="true">Channel</span>
            <Select aria-label="Channel" name="channel" value={draft()!.channel} onChange={(event) => setDraft({ ...draft()!, channel: Number(event.currentTarget.value) })}>
              <For each={CHANNELS}>
                {(channel) => (
                  <option value={channel} selected={channel === draft()!.channel}>
                    {channel + 1}
                  </option>
                )}
              </For>
            </Select>
          </span>
          <span class="mm-buttons">
            <Button type="submit" variant="primary" disabled={busy() || props.lost || !valid()}>
              Save
            </Button>
            <Button disabled={busy()} onClick={() => setDraft(undefined)}>
              Cancel
            </Button>
          </span>
        </form>
      </Show>
      <ErrorLine message={failure()} />
    </li>
  );
}
