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
  target: Pick<TargetMidi, 'name' | 'port' | 'openPort' | 'off' | 'send' | 'owes' | 'check'>;
}) {
  const { host, target } = options;
  const { off } = target;
  /** An input on a port the app talks on would take what the device there says as playing, and send it back to the target. */
  const refuse = (port: string) => {
    if (port === target.port()) return `${port} is the selected target. Its own port cannot be an input.`;
    if (port === target.openPort()) return `The workbench has ${port} open itself. It cannot be an input.`;
    return undefined;
  };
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
  const [checking, setChecking] = createSignal(false);
  const [unanswered, setUnanswered] = createSignal('');
  /** "Check device": one at a time; its failure shows until the next one or until the target answers. */
  const check = async () => {
    if (checking()) return;
    setChecking(true);
    setUnanswered('');
    try {
      await target.check();
    } catch (cause) {
      setUnanswered(errorText(cause));
    } finally {
      setChecking(false);
    }
  };
  const device = { owes: target.owes, checking, unanswered, check };
  return { settings, controller, input, off, player: target.name, last, error, device };
}

export type MidiInstrument = ReturnType<typeof createMidiInstrument>;
