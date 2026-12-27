import { For, Show } from 'solid-js';
import { Button, ErrorLine, SettingRow, StatusChip } from '@digi/module-ui/ui';
import type { Action, Key } from './gen/shortcuts_pb.js';
import { actionNotes, keysText } from './shortcut-text';
import type { ShortcutsService } from './shortcuts-service';
import EditForm from './EditForm';
import type { WriteResult } from './write-result';

export interface ActionRowProps {
  service: ShortcutsService;
  action: Action;
  keys: readonly Key[];
  editing: boolean;
  /** What the last change of this action said. */
  notice: WriteResult | undefined;
  /** A change is on its way or the device does not answer. */
  busy: boolean;
  lost: boolean;
  onEdit(): void;
  onReset(): void;
  onSaved(result: WriteResult): void;
  onCancel(): void;
}

/** One action: its label and keys, what to know about them, and the form that changes them. */
export default function ActionRow(props: ActionRowProps) {
  const notes = () => actionNotes(props.action);
  return (
    <li class="sm-action">
      <SettingRow
        as="div"
        label={props.action.label}
        description={
          notes().length ? (
            <For each={notes()}>{(note) => <span class="sm-note">{note}</span>}</For>
          ) : undefined
        }
      >
        <div class="sm-side">
          <kbd class="sm-keys" classList={{ 'sm-clash': props.action.clash || props.action.noRoom }}>
            {keysText(props.keys, props.action)}
          </kbd>
          <span class="sm-state">
            <Show when={props.action.changed}>
              <StatusChip tone="neutral">changed</StatusChip>
            </Show>
          </span>
          <span class="sm-buttons">
            <Button disabled={props.editing || props.lost} onClick={() => props.onEdit()}>
              Edit
            </Button>
            <span class="sm-reset">
              <Show when={props.action.changed}>
                <Button disabled={props.editing || props.busy || props.lost} onClick={() => props.onReset()}>
                  Reset
                </Button>
              </Show>
            </span>
          </span>
        </div>
      </SettingRow>
      <Show when={props.editing}>
        <EditForm
          service={props.service}
          action={props.action}
          keys={props.keys}
          lost={props.lost}
          onSaved={(result) => props.onSaved(result)}
          onCancel={() => props.onCancel()}
        />
      </Show>
      <Show when={props.notice?.text}>
        <div class="sm-notice">
          <Show when={props.notice?.failed} fallback={<p role="status">{props.notice?.text}</p>}>
            <ErrorLine message={props.notice!.text} />
          </Show>
        </div>
      </Show>
    </li>
  );
}
