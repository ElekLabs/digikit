import fs from 'node:fs';
import path from 'node:path';
import { repoRoot, type Device } from '../firmware-inputs.ts';
import { parse } from 'smol-toml';
import { usbPortAddresses } from '@digi/dk-session';
import { registry } from '@digi/devices/node';
import { concernOf, portConcern as ownerConcern, portText as ownerText } from '@digi/devices/ports';

/** The one reader of devices/<profile>.toml and the port folders ports/<device>-<firmware>/. Only the keys read by the tests are typed. */
export interface DeviceProfile {
  limits: { fx_slots: number } & Record<string, number>;
  digikit: { id: number; name: string; peek: [number, number][]; dsp_area_bytes: number; sample_path_max: number };
  /** The kit object and its Sound objects (finding 02, 61): `kit_ptr` holds the pointer to the live kit; track t's Sound object is at kit + `sound_off` + `sound_stride` * t, its parameter array 0x14 into it, `sound_words` halfwords long. `lfo_live`: word 0 of track 1 in the array the LFO tick adds its output to (a row is `sound_words` halfwords); `lfo_phase`: the phase accumulator of LFO 1 of voice slot 0 (finding 149), slot s at `lfo_phase_stride` * s, `lfo_slots` slots; `lfo_frame`: Sound index 25 of voice slot 0 in the DSP transmit frame (the final value of each handler run), slot s at `lfo_frame_stride` * s, `lfo_frame_words` indices from 25. */
  fx: FxFacts;
  /** `[input]`: `keys` maps a logical key name to the firmware key index; `swallowed_release` is the chord whose release a stock view swallows (finding 220): hold `held`, press and release `key`. */
  input: { keys: Record<string, number>; swallowed_release?: { held: string; key: string } };
  /** `[ui]`: `brain_ptr`, the Brain pointer global (the port anchor `cf.view.value.brain`). The view stack and boot window facts are read by `@digi/test-support` `bootWindowFacts`. */
  ui: { brain_ptr: number };
  /** `[midi]`: `track_channels[n]` is the factory MIDI channel (1-16) of track n+1. */
  midi?: { track_channels: number[] };
  capabilities: { card: 'path-fs' | 'slots' | 'none' | 'unknown'; dsp?: string } & Record<
    string,
    string | boolean | undefined
  >;
  adapter?: {
    /** `[adapter.machine]`: the knob positions of a module's parameters; `tune_slot` is absent on a device without a stock TUNE knob. */
    machine?: { param_slots?: number[]; tune_slot?: number };
    peer_audio?: {
      state_base: number;
      main_mailbox: number;
      main_frame: number;
      stock_frame: number;
      tune_center: number;
      tune_slot: number;
    };
  };
  modules?: {
    frame?: { base: number; stride: number; group: number; gap: number; mirror_base: number };
    knobs?: { param_slots?: number[] };
  };
  storage?: { samples?: string };
  card: {
    regions?: { role: string; sector: number }[];
    /** The firmware's own slot pools (`[card.pools.NAME]`). */
    pools?: Record<string, { base_sector: number; stride_sectors: number; slots: number }>;
    store: {
      first_sector: number;
      end_sector: number;
      header_b_sector: number;
      selection_sectors?: number;
      settings_sectors?: number;
    };
  };
}

/** `[fx]`: the kit object and the effect pages (docs/design/digikit-registry.md "Effect pages"). Only the keys the tests read are typed. */
export interface FxFacts {
  kit_ptr: number;
  array_off: number;
  page_first: number;
  value_indices: number[];
  template_percent: number;
  template_bipolar: number;
  template_mix: number;
  kit_skew: number;
  tail_off: number;
  track_page: number;
  sound_off: number;
  sound_stride: number;
  sound_words: number;
  send_template: number;
  send_indices: number[];
  /** The address of the firmware's second per-code table: a value-class object of 0x44 bytes for each parameter code. */
  value_classes: number;
  /** The firmware's kit-library sector ranges (hi exclusive). */
  kit_areas: [number, number][];
  lfo_live: number;
  lfo_phase: number;
  lfo_phase_stride: number;
  lfo_slots: number;
  lfo_frame: number;
  lfo_frame_stride: number;
  lfo_frame_words: number;
}

export interface PortRegion {
  name: string;
  cpu: string;
  start: number;
  end: number;
  /** `[lo, hi]` pairs cut out of the region. */
  excludes?: [number, number][];
}

export interface PortFile {
  region?: PortRegion[];
  anchor?: { name: string; addr?: number; src?: number }[];
}

/** The concern file of an anchor or hook name, relative to the port folder and without `.toml`: `cf.usb.fn.x` is `usb`, `dsp.fx.value.y` is `dsp/fx`, `cf.main` is `main` (tools/patchkit/port_files.py). */
export const portConcernOf = concernOf;

const PROFILES: Record<Device, string> = { dt2: 'digitakt-ii', dn2: 'digitone-ii', st: 'syntakt' };

const readToml = <T>(...parts: string[]) => parse(fs.readFileSync(path.join(repoRoot(), ...parts), 'utf8')) as T;

const profiles = new Map<Device, DeviceProfile>();

/** The profile of `device`, read once: a checked-in file does not change under a run, and the safety checks ask for it on every call. A copy, so a caller may edit it. */
export const deviceProfile = (device: Device): DeviceProfile => {
  let profile = profiles.get(device);
  if (!profile) {
    profile = readToml<DeviceProfile>('devices', `${PROFILES[device]}.toml`);
    // `fx_slots` and `send_slots` are in the generated chain-numbers.toml, not in the device file: the registry has them with the other limits
    profile.limits = { ...profile.limits, ...registry().get(device).limits };
    profiles.set(device, profile);
  }
  return structuredClone(profile);
};

/** The LED index (the byte of `leds.get`) of the panel key `label` of `device`, from its key table `devices/<profile>-leds.toml`. Throws for a key with no LED. */
export function panelLedIndex(device: Device, label: string): number {
  const doc = readToml<{ key: { label: string; led?: number }[] }>('devices', `${PROFILES[device]}-leds.toml`);
  const led = doc.key.find((row) => row.label === label)?.led;
  if (led === undefined) throw new Error(`${device} has no LED for the key ${label}`);
  return led;
}

const portId = (device: Device, firmware: string) => `${device}-${firmware}`;

/** `[port]`, `[limits]` and the regions of the port of `firmware` (its `port.toml`). */
export const portHead = (device: Device, firmware: string) =>
  parse(ownerConcern(portId(device, firmware), 'port')) as PortFile;

/** One concern file of the port (`concern` as `portConcernOf` gives it): its anchors and hooks, read from that one file. A missing file is an error; `optional` gives an empty file. */
export function portConcern(device: Device, firmware: string, concern: string, optional = false): PortFile {
  const text = ownerConcern(portId(device, firmware), concern, optional);
  return text === undefined ? {} : parse(text);
}

/** The whole port: the head and every concern file merged, anchors sorted by name. Prefer `portHead` and `portConcern`: they read one file. */
export function portDeclaration(device: Device, firmware: string): PortFile {
  const whole = parse(ownerText(portId(device, firmware))) as PortFile;
  return {
    region: whole.region ?? [],
    anchor: [...(whole.anchor ?? [])].toSorted((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0)),
  };
}

/** The module store of a device in absolute card sectors (`end` exclusive), as in tools/patchkit/pk_device.py `store_of`. */
export function cardStore(device: Device) {
  const s = deviceProfile(device).card.store;
  const selection = s.selection_sectors ?? 2;
  const settings = s.settings_sectors ?? 32;
  const setA = s.end_sector - selection - settings;
  return {
    first: s.first_sector,
    end: s.end_sector,
    selA: s.end_sector - selection,
    selB: s.end_sector - selection + 1,
    setA,
    setB: setA + settings / 2,
    /** Sectors of one settings copy. */
    setCopySectors: settings / 2,
  };
}

/** The module store in absolute card sectors, with the sectors a store may use (`limit`) and the first sector of the firmware's own project area. */
export function uploadStore(device: Device) {
  const profile = deviceProfile(device);
  const project = profile.card.regions?.find((r) => r.role === 'working-project');
  if (!project) throw new Error(`${device}: no working-project card region`);
  const store = cardStore(device);
  return { ...store, limit: profile.card.store.header_b_sector - store.first, firmwareFirst: project.sector };
}

/** The sectors of the firmware's sound and kit library (`[card.pools]`), [lo, hi); the Syntakt has sounds alone. */
export function libraryAreas(device: Device): [number, number][] {
  const pools = deviceProfile(device).card.pools;
  if (!pools?.sounds) throw new Error(`${device}: no sound pool on the card`);
  return [pools.sounds, pools.kits]
    .filter((p) => p !== undefined)
    .map((p) => [p.base_sector, p.base_sector + p.stride_sectors * p.slots]);
}

/** The `cf.expansion` region of the port file: [lo, hi). */
export function expansionRegion(device: Device, firmware: string): [number, number] {
  const region = portHead(device, firmware).region?.find((r) => r.name === 'cf.expansion');
  if (!region) throw new Error(`no cf.expansion region in ${device}-${firmware}`);
  return [region.start, region.end];
}

/**
 * Everything the firmware does not own: from the end of its flash cave (`cf.flash_cave`, the last of its own image) to the end of `cf.expansion`. The runtime
 * core is placed in the expansion region; the arena that loads the modules and services is bss of the runtime's image below it. [lo, hi).
 */
export function loadedCodeRange(device: Device, firmware: string): [number, number] {
  const regions = portHead(device, firmware).region ?? [];
  const cave = regions.find((r) => r.name === 'cf.flash_cave');
  const expansion = regions.find((r) => r.name === 'cf.expansion');
  if (!cave || !expansion) throw new Error(`no cf.flash_cave or cf.expansion region in ${device}-${firmware}`);
  return [cave.end, expansion.end];
}

/** The address of the port anchor `name` (exactly one must exist). */
export function portAnchorAddress(device: Device, firmware: string, name: string): number {
  const anchors = (portConcern(device, firmware, portConcernOf(name)).anchor ?? []).filter((a) => a.name === name);
  if (anchors.length !== 1) throw new Error(`expected exactly one ${name} anchor, found ${anchors.length}`);
  const address = anchors[0]!.addr;
  if (typeof address !== 'number' || !Number.isInteger(address) || address <= 0)
    throw new Error(`${name}: invalid address`);
  return address;
}

/** What the emulator bulk link needs of the firmware: the pointer to the USB port table and the stock connect callback of port entry 2. */
export const emuBulkAddresses = (device: Device, firmware: string) =>
  usbPortAddresses(portConcern(device, firmware, 'usb').anchor ?? []);

/** Whether the port of `firmware` declares the anchor `name`: a test of a firmware site runs on the devices whose port has it. */
export const portHasAnchor = (device: Device, firmware: string, name: string): boolean =>
  (portConcern(device, firmware, portConcernOf(name)).anchor ?? []).some((a) => a.name === name);

/** Whether the port of `firmware` names the FX send slot bus (the devices that sum the send over voice slots). */
export const hasSlotBus = (device: Device, firmware: string): boolean =>
  deviceProfile(device).capabilities.dsp === 'sharc' && portHasAnchor(device, firmware, 'dsp.fx.value.send.slot_bus');

/** The address of the DN2 FX send slot bus, from its port anchor. */
export const slotBusAddress = (device: Device, firmware: string): number =>
  portAnchorAddress(device, firmware, 'dsp.fx.value.send.slot_bus');

/** Word of track 1 whose third byte is the machine type; the tracks lie 0x450 apart (finding 02). */
export const TRACK_OBJ_WORD = 0x4265338c;

/** The firmware's kit-library sector ranges (hi exclusive, `[fx] kit_areas`), which the fixed FX write-safety policies allow; none on a device without `[fx]`. */
export const kitAreas = (device: Device): [number, number][] => deviceProfile(device).fx?.kit_areas ?? [];

/** The device facts the FX route suites use (sectors, hi exclusive): from the device files and the constants above, one function for every suite that needs them. */
export interface FxProfile {
  fx_slots: number;
  send_slots: number;
  track_type_word: number;
  value_classes: number;
  selection: { copy_a: number; copy_b: number };
  settings: { copy_a: number; copy_b: number };
  kit_areas: [number, number][];
  fx: FxFacts;
}

export function fxProfile(device: Device): FxProfile {
  const profile = deviceProfile(device);
  const store = cardStore(device);
  return {
    track_type_word: TRACK_OBJ_WORD,
    value_classes: profile.fx.value_classes,
    selection: { copy_a: store.selA, copy_b: store.selB },
    fx_slots: profile.limits.fx_slots,
    send_slots: profile.limits.send_slots!,
    settings: { copy_a: store.setA, copy_b: store.setB },
    kit_areas: kitAreas(device),
    fx: profile.fx,
  };
}

/** The effect slots of a device (`limits.fx_slots` of its profile). */
export function slotsFor(device: Device): number {
  return deviceProfile(device).limits.fx_slots;
}
