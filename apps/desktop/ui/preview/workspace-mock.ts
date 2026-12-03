// The workspace commands of the browser preview: one saved hardware workspace on disk that Open… finds, and the quit handshake of the
// window. Every call is recorded in `window.__hostCalls` ({ cmd, args }), so a script reads what the page asked of the host.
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
    attachments: [],
  },
});

const SLOT = '/preview/unsaved';
/** The unsaved workspace the app opens for a firmware file: an emulator workspace on the device the file's name says. */
const unsaved = (input: { firmware: string; runtime: boolean; dsp: boolean }) => ({
  root: SLOT,
  document: {
    schema: 'dk.workspace/3',
    id: 'preview-unsaved',
    name: 'Untitled Workspace',
    device: deviceOfFirmware(input.firmware),
    target: 'emulator',
    emulator: {
      firmware: {
        path: input.firmware,
        sha256: 'a'.repeat(64),
        runtime: input.runtime,
        dsp: input.dsp,
        imageSha256: null,
      },
      restoreCheckpoint: true,
      card: { origin: 'built', checkpoint: null },
    },
    attachments: [],
  },
});

type Calls = { cmd: string; args: unknown }[];
const calls = ((window as unknown as { __hostCalls?: Calls }).__hostCalls ??= []);

/** The answer to a workspace command, or `undefined` when the command is not one of the workspace's. */
export function workspaceCommand(cmd: string, args: any): { value: unknown } | undefined {
  if (!cmd.startsWith('workspace_')) return undefined;
  calls.push({ cmd, args });
  switch (cmd) {
    case 'workspace_slot_root':
      return { value: SLOT };
    case 'workspace_create_unsaved':
      return { value: unsaved(args.input) };
    case 'workspace_mount':
      return { value: [{ root: args.root, document: args.document }, '/preview/card', null] };
    case 'workspace_refollow':
      return { value: { sha256: 'a'.repeat(64), device: DEFAULT_DEVICE } };
    case 'workspace_card_digest':
      return { value: 'preview-digest' };
    case 'workspace_pick':
      return { value: ROOT };
    case 'workspace_open':
      return { value: saved() };
    case 'workspace_persist':
      return { value: { root: args.input.root } };
    case 'workspace_quit_listen':
    case 'workspace_quit_ack':
    case 'workspace_quit':
    case 'workspace_quit_fallback':
    case 'workspace_track':
    case 'workspace_release':
    case 'workspace_preserve':
    case 'workspace_discard_working':
    case 'workspace_set_actions_enabled':
    case 'workspace_set_view_checks':
    case 'workspace_layout_write':
      return { value: undefined };
    case 'workspace_layout_read':
      return { value: null }; // the preview keeps its layout in the page's storage only
    default:
      return undefined;
  }
}
