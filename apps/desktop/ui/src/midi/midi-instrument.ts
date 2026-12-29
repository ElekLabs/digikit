// The MIDI Controller instrument as one object for the shell: its settings, its stream to the emulated device (`midi.usb.in`, the
// firmware's own USB MIDI receive path), its controls and its input. It lives as long as the shell, so a chosen input stays forwarded while another instrument
// shows. It never sends to a real device.
import { createSignal, onCleanup, type Accessor } from 'solid-js';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import { deviceNameOf, deviceOfPort } from '@digi/workbench-core/data/device-profiles.ts';
import { createEmuMidiSink } from '@digi/workbench-core/midi/emu-midi-sink.ts';
import { createMidiStream } from '@digi/workbench-core/midi/midi-stream.ts';
import { errorText } from '@digi/error-text';
import { createMidiController } from './midi-controller';
import { createMidiInput } from './midi-input';
import { createLastReader, type LastMessage } from './midi-last';
import { createMidiSettings } from './midi-settings';

/** Why the panel cannot send now; '' when it can. */
export function midiOffReason(target: {
  emulator: boolean;
  switching: boolean;
  booting: boolean;
  loaded: boolean;
  paused: boolean;
}): string {
  if (target.switching) return 'The target is switching.';
  if (!target.emulator) return 'This panel sends to the emulator only. Select the emulator in the Target menu.';
  if (target.booting) return 'The emulator is booting.';
  if (!target.loaded) return 'The emulator is not running. Start it to send MIDI.';
  if (target.paused) return 'The emulator is paused. Run it to send MIDI.';
  return '';
}

/** A port named like a device is that device's: Transfer and Remote use it. */
export function deviceRefusal(port: string): string | undefined {
  const device = deviceOfPort(port);
  return device && `${port} is a ${deviceNameOf(device)}. Its port stays for Transfer and Remote.`;
}

export function createMidiInstrument(options: {
  host: Pick<Host, 'rpc' | 'ports'>;
  storage: KeyValue;
  workspaceId: Accessor<string | undefined>;
  off: Accessor<string>;
}) {
  const { host, off } = options;
  const settings = createMidiSettings({ storage: options.storage, id: options.workspaceId });
  const [last, setLast] = createSignal<LastMessage>();
  const [error, setError] = createSignal('');
  const reader = createLastReader();
  const stream = createMidiStream({
    sink: createEmuMidiSink((method, params) => host.rpc.call(method, params)),
    sent: (bytes) => setLast(reader.read(bytes)),
    failed: (cause) => setError(errorText(cause)),
    recovered: () => setError(''),
  });
  const controller = createMidiController({ settings, off, stream });
  const input = createMidiInput({
    host: host.ports.midiIn,
    chosen: () => settings.value().input,
    off,
    refuse: deviceRefusal,
    deliver: (bytes) => stream.push({ kind: 'raw', bytes }),
  });
  onCleanup(controller.releaseAll);
  return { settings, controller, input, off, last, error };
}

export type MidiInstrument = ReturnType<typeof createMidiInstrument>;
