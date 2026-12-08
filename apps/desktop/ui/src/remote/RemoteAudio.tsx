import { Show, createEffect, on, onCleanup, onMount, untrack } from 'solid-js';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import { useTransferApp } from '@digi/workbench-core/transfer/app-context.ts';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import type { AudioInput } from '@digi/workbench-core/host/host.ts';
import type { RemoteAudioController } from './audio';

/** The footer's monitor of the MIDI target's USB audio; its controller is shared with the target test, which records the same input. */
export default function RemoteAudio(props: { audio: RemoteAudioController; source: () => TargetBinding }) {
  const app = useTransferApp();
  const audio = untrack(() => props.audio);
  createEffect(
    on(
      () => [props.source(), app.target.switching()] as const,
      ([source, switching]) => {
        if (switching) return;
        if (source.target.kind !== 'midi') {
          void audio.select();
          return;
        }
        const unbind = source.beforeLeave(audio.release);
        onCleanup(unbind);
        void audio.select(source.target.port);
      },
    ),
  );
  onMount(() => {
    const timer = setInterval(() => void audio.check(), 1000);
    onCleanup(() => clearInterval(timer));
  });
  onCleanup(() => void audio.select());
  const inputLabel = (input: AudioInput) =>
    audio.state().inputs.some((other) => other !== input && other.name === input.name)
      ? `${input.name} — ${input.id}`
      : input.name;
  const current = () => {
    const { choice, inputs } = audio.state();
    if (choice === 'auto') return 'Auto';
    if (choice === 'off') return 'Off';
    const input = inputs.find((item) => item.id === choice);
    return input ? inputLabel(input) : 'Unavailable';
  };
  const items = (): MenuItem[] => {
    const state = audio.state();
    const note = state.error ?? state.output ?? (state.choice === 'auto' ? 'Choose an input if needed' : '');
    const choice = (id: string, label: string): MenuItem => ({
      kind: 'check',
      label,
      checked: state.choice === id,
      toggle: () => void audio.choose(id),
    });
    return [
      ...(note ? [{ kind: 'info', label: note } satisfies MenuItem] : []),
      choice('auto', 'Auto'),
      choice('off', 'Off'),
      ...state.inputs.map((input) => choice(input.id, inputLabel(input))),
      { kind: 'separator' },
      { kind: 'action', id: 'rescan', label: 'Rescan Inputs…', run: () => void audio.refresh() },
    ];
  };
  return (
    <Show when={props.source().target.kind === 'midi'}>
      <MenuButton
        class={audio.state().error ? 'reading remote-audio warn' : 'reading remote-audio'}
        label="USB audio input"
        title={audio.state().error ?? audio.state().output ?? 'The input that carries the device audio'}
        items={items()}
        disabled={app.target.switching()}
      >
        USB audio: {current()}
        <span class="caret" aria-hidden="true">
          ▾
        </span>
      </MenuButton>
    </Show>
  );
}
