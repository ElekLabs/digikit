// The workspace commands of the browser preview: one saved hardware workspace on disk that Open… finds, and the quit handshake of the
// window. Every call is recorded in `window.__hostCalls` ({ cmd, args }), so a script reads what the page asked of the host.
import { fields, text } from './wire-fields';
import { previewBootFile } from './card-mock';
import { deviceNameOf, runtimeDeviceIds } from '@digi/workbench-core/data/device-profiles.ts';

const ROOT = '/preview/workspaces/demo';
const DEFAULT_DEVICE = runtimeDeviceIds[0]!;
/** The device a firmware file's name says (the first word of a device's registry name), else the default device. */
const deviceOfFirmware = (firmware: string) =>
  runtimeDeviceIds.find((id) => firmware.toLowerCase().includes(deviceNameOf(id).split(' ')[0]!.toLowerCase())) ??
  DEFAULT_DEVICE;
const saved = () => ({
  root: ROOT,
  document: {
    schema: 'dk.workspace/3',
    id: 'preview-demo',
    name: 'Demo',
    device: DEFAULT_DEVICE,
    target: 'hardware',
    hardware: { port: `Elektron ${deviceNameOf(DEFAULT_DEVICE)}` },
  },
});

const SLOT = '/preview/unsaved';
/** The unsaved workspace the app opens for a firmware file: an emulator workspace on the device the file's name says. */
const emulatorSection = (input: { firmware: string; runtime: boolean; dsp: boolean }) => ({
  firmware: {
    path: input.firmware,
    sha256: 'a'.repeat(64),
    runtime: input.runtime,
    dsp: input.dsp,
    imageSha256: null,
  },
  restoreCheckpoint: true,
  card: { origin: 'built', checkpoint: null },
});
const unsaved = (input: { firmware: string; runtime: boolean; dsp: boolean }) => ({
  root: SLOT,
  document: {
    schema: 'dk.workspace/3',
    id: 'preview-unsaved',
    name: 'Untitled Workspace',
    device: deviceOfFirmware(input.firmware),
    target: 'emulator',
    emulator: emulatorSection(input),
  },
});

/** The unsaved workspace of a fresh start: no device, no target, no sections. */
const emptySlot = () => ({
  root: SLOT,
  document: { schema: 'dk.workspace/3', id: 'preview-slot', name: 'Untitled Workspace' },
});

/** The slot after Set Up Emulator: the emulator section the set-up step writes, so the Target menu has an Emulator row (scene parameter `setup`). */
const setUpSlot = () => {
  const empty = emptySlot();
  return {
    ...empty,
    document: {
      ...empty.document,
      emulator: emulatorSection({
        firmware: previewBootFile(new URLSearchParams(location.search)),
        runtime: true,
        dsp: true,
      }),
    },
  };
};
const slot = () => (new URLSearchParams(location.search).has('setup') ? setUpSlot() : emptySlot());

type Calls = { cmd: string; args: unknown }[];
const calls = ((window as unknown as { __hostCalls?: Calls }).__hostCalls ??= []);

/** The answer to a workspace command, or `undefined` when the command is not one of the workspace's. */
/** The input of a create command, read from its wire fields. */
const inputOf = (value: unknown) => {
  const f = fields(value);
  return { firmware: text(f.firmware), runtime: !!f.runtime, dsp: !!f.dsp };
};

export function workspaceCommand(cmd: string, args: unknown): { value: unknown } | undefined {
  if (!cmd.startsWith('workspace_')) return undefined;
  // the wire arguments are not typed: a command reads the fields it names
  const a = fields(args);
  calls.push({ cmd, args });
  switch (cmd) {
    case 'workspace_slot_root':
      return { value: SLOT };
    case 'workspace_open_slot':
    case 'workspace_reset_slot':
      return { value: slot() };
    case 'workspace_create_unsaved':
      return { value: unsaved(inputOf(a.input)) };
    case 'workspace_mount':
      return {
        value: { card: '/preview/card', firmwarePath: fields(fields(fields(a.document).emulator).firmware).path },
      };
    case 'workspace_refollow':
      return { value: { sha256: 'a'.repeat(64), device: DEFAULT_DEVICE } };
    case 'workspace_resume_pair':
      return { value: null };
    case 'workspace_card_digest':
      return { value: 'preview-digest' };
    case 'workspace_pick':
      return { value: ROOT };
    case 'workspace_open':
      // the unsaved slot is a folder of its own: opening it is how the app finds it again
      return { value: a.file === SLOT ? slot() : saved() };
    case 'workspace_persist':
      return { value: { root: fields(a.input).root } };
    case 'workspace_quit_listen':
    case 'workspace_quit_ack':
    case 'workspace_quit':
    case 'workspace_quit_fallback':
    case 'workspace_track':
    case 'workspace_release':
    case 'workspace_preserve':
    case 'workspace_discard_working':
      return { value: undefined };
    default:
      return undefined;
  }
}
