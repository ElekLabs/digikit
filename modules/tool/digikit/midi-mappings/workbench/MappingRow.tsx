import { For, Show, createSignal, onCleanup } from 'solid-js';
import { Button, ErrorLine, Select, SettingRow, StatusChip, TextInput } from '@digi/module-ui/ui';
import { State, type Mapping, type Record as SavedRecord } from './gen/midi_mappings_pb.js';
import { NOTE, NRPN, channelOf, deleteFailure, isAction, kindOf, sourceText, stateText, writeFailure } from './mapping-text';
import type { MappingsService } from './midi-mappings-service';

export interface MappingRowProps {
  service: MappingsService;
  mapping: Mapping;
  /** The device does not answer. */
  lost: boolean;
}

const CHANNELS = Array.from({ length: 16 }, (_, channel) => channel);
const RANGE = [
  { name: 'from', label: 'From', max: 127 },
  { name: 'to', label: 'To', max: 127 },
] as const;

/** What the form changes: the range of a knob, and the number of the control as its kind has it. */
const fieldsOf = (record: SavedRecord) => [
  ...(isAction(record) ? [] : RANGE),
  { name: 'number' as const, label: kindOf(record) === NRPN ? 'NRPN' : kindOf(record) === NOTE ? 'Note' : 'CC', max: kindOf(record) === NRPN ? 16383 : 127 },
];

/** One mapping: its knob, its source and range, what to know about it, and the form that changes it. */
export default function MappingRow(props: MappingRowProps) {
  /** The open form: its values, and the record that it was opened on. A later read of the list does not change them. */
  const [draft, setDraft] = createSignal<{ seen: SavedRecord; from: number; to: number; number: number; channel: number }>();
  const [failure, setFailure] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  let open = true;
  onCleanup(() => {
    open = false;
  });

  const usable = () => props.mapping.state !== State.UNUSABLE;
  const name = () => props.mapping.name;
  const valid = () => fieldsOf(draft()!.seen).every(({ name: field, max }) => Number.isInteger(draft()![field]) && draft()![field] >= 0 && draft()![field] <= max);

  function edit() {
    const seen = props.mapping.record;
    if (!seen) return;
    setFailure('');
    setDraft({ seen, from: seen.from, to: seen.to, number: seen.number, channel: channelOf(seen) });
  }

  /** The values of the form, for the slot that holds the record it was opened on: the device refuses any other. */
  function save() {
    const { seen, from, to, number, channel } = draft()!;
    void send(props.service.change({ slot: props.mapping.slot, seen, from, to, number, channel }), writeFailure);
  }

  async function send(request: ReturnType<MappingsService['delete']>, words: typeof writeFailure) {
    setFailure('');
    setBusy(true);
    const out = await request;
    if (!open) return;
    setBusy(false);
    setFailure(words(out));
    if (!words(out)) setDraft(undefined);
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
                {sourceText(props.mapping.record)}
                {isAction(props.mapping.record) ? '' : `, ${props.mapping.record?.from} to ${props.mapping.record?.to}`}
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
            onClick={() => void send(props.service.delete({ slot: props.mapping.slot, seen: props.mapping.record }), deleteFailure)}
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
            save();
          }}
        >
          <For each={fieldsOf(draft()!.seen)}>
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
          <ErrorLine message={failure()} />
        </form>
      </Show>
      <Show when={!draft()}>
        <ErrorLine message={failure()} />
      </Show>
    </li>
  );
}
