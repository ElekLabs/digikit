// The popover that says what a knob sends: a CC number, or an NRPN's two bytes. A number outside 0 to 127 is not taken.
import { Show } from 'solid-js';
import Popover from '@digi/workbench-core/ui/menu/Popover.tsx';
import Segmented from '@digi/workbench-core/ui/components/Segmented.tsx';
import { knobAddress, type KnobAddress } from './midi-settings';

export default function AddressEditor(props: {
  /** The knob being edited; none: closed. */
  editing: { knob: number; anchor: HTMLElement; address: KnobAddress } | undefined;
  onChange(knob: number, address: KnobAddress): void;
  onClose(): void;
}) {
  const Field = (p: { label: string; value: number; to(value: number): unknown }) => (
    <label>
      <span>{p.label}</span>
      <input
        type="number"
        min="0"
        max="127"
        value={p.value}
        onChange={(e) => {
          const next = e.currentTarget.value === '' ? undefined : knobAddress(p.to(Number(e.currentTarget.value)));
          if (next) props.onChange(props.editing!.knob, next);
          else e.currentTarget.value = String(p.value);
        }}
      />
    </label>
  );

  return (
    <Popover
      open={!!props.editing}
      anchor={props.editing?.anchor}
      class="midi-address-pop"
      label={props.editing ? `What knob ${props.editing.knob + 1} sends` : 'What the knob sends'}
      onOpenChange={(open) => !open && props.onClose()}
    >
      <Show when={props.editing}>
        {(editing) => {
          const address = () => editing().address;
          const cc = () => {
            const a = address();
            return a.kind === 'cc' ? a : undefined;
          };
          const nrpn = () => {
            const a = address();
            return a.kind === 'nrpn' ? a : undefined;
          };
          return (
            <div class="midi-address-form">
              <Segmented
                label="Message kind"
                options={[
                  { id: 'cc', label: 'CC' },
                  { id: 'nrpn', label: 'NRPN' },
                ]}
                value={address().kind}
                onChange={(kind) =>
                  props.onChange(
                    editing().knob,
                    kind === 'cc' ? { kind, number: 74 } : { kind: 'nrpn', msb: 1, lsb: 20 },
                  )
                }
              />
              <Show when={cc()}>
                {(a) => <Field label="Number" value={a().number} to={(number) => ({ ...a(), number })} />}
              </Show>
              <Show when={nrpn()}>
                {(a) => (
                  <>
                    <Field label="MSB" value={a().msb} to={(msb) => ({ ...a(), msb })} />
                    <Field label="LSB" value={a().lsb} to={(lsb) => ({ ...a(), lsb })} />
                  </>
                )}
              </Show>
            </div>
          );
        }}
      </Show>
    </Popover>
  );
}
