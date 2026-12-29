// The MIDI Controller instrument as one object for the shell: its settings, its stream to the selected target (the target's MIDI,
// workbench-core's transfer/target-midi.ts), its controls and its input. It lives as long as the shell, so a chosen input stays forwarded
// while another instrument shows. It knows one thing of the target: its MIDI.
import { createSignal, onCleanup, type Accessor } from 'solid-js';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import { createMidiStream } from '@digi/workbench-core/midi/midi-stream.ts';
import type { TargetMidi } from '@digi/workbench-core/transfer/target-midi.ts';
import { errorText } from '@digi/error-text';
import { createMidiController } from './midi-controller';
import { createMidiInput } from './midi-input';
import { createLastReader, type LastMessage } from './midi-last';
import { createMidiSettings } from './midi-settings';

export function createMidiInstrument(options: {
  host: Pick<Host, 'ports'>;
  storage: KeyValue;
  workspaceId: Accessor<string | undefined>;
  target: Pick<TargetMidi, 'name' | 'port' | 'off' | 'send'>;
}) {
  const { host, target } = options;
  const { off } = target;
  /** The selected target's own port as an input would play the target's output back into it. */
  const refuse = (port: string) =>
    port === target.port() ? `${port} is the selected target. Its own port cannot be an input.` : undefined;
  const settings = createMidiSettings({ storage: options.storage, id: options.workspaceId });
  const [last, setLast] = createSignal<LastMessage>();
  const [error, setError] = createSignal('');
  const reader = createLastReader();
  const stream = createMidiStream({
    sink: target,
    sent: (bytes) => setLast(reader.read(bytes)),
    failed: (cause) => setError(errorText(cause)),
    recovered: () => setError(''),
  });
  const controller = createMidiController({ settings, off, player: target.name, stream });
  const input = createMidiInput({
    host: host.ports.midiIn,
    chosen: () => settings.value().input,
    off,
    refuse,
    deliver: (bytes) => stream.push({ kind: 'raw', bytes }),
  });
  onCleanup(controller.releaseAll);
  return { settings, controller, input, off, player: target.name, last, error };
}

export type MidiInstrument = ReturnType<typeof createMidiInstrument>;
