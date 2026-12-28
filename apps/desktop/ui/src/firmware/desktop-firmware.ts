// The desktop workbench's side of the Firmware page (packages/workbench-core/src/firmware/env.ts): patchkit in process through the Tauri command
// `firmware_prepare` (the checkout's modules, ports and device files), the Rust sender and the RPC flash machine through patchkit.wasm (the same code the site runs),
// the system's save dialog, and the Log panel. The MIDI port is the Transfer pane's (desktop-env.ts).
import type { TransferApp } from '@digi/workbench-core/transfer/app.ts';
import { createPageLeave } from '@digi/workbench-core/firmware/page-leave.ts';
import type { FirmwareEnv } from '@digi/workbench-core/firmware/env.ts';
import { preparedFromSummary, type FlashSummary } from '@digi/workbench-core/patch/patchkit-core.ts';
import { senderKit } from '@digi/workbench-core/patch/sender-kit.ts';
import { createDesktopDefaultModules } from '../modules/default-modules';
import { hostWasmSource } from '../desktop-wasm';
import { flashEntry } from '../log/log-core';
import type { LogWriter } from '../log/log';
import { hostSystemPackage } from '@digi/workbench-core/runtime/system-package-source.ts';
import { createEmulatorFlash } from './emulator-flash';
import type { Edition } from '@digi/workbench-core/edition/edition.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';

/** The answer of `firmware_prepare`: 4 bytes of JSON length (big endian), the summary JSON, the image. */
export function unpack(buf: Uint8Array): { summary: FlashSummary; image: Uint8Array } {
  const n = new DataView(buf.buffer, buf.byteOffset, buf.byteLength).getUint32(0);
  return {
    summary: JSON.parse(new TextDecoder().decode(buf.subarray(4, 4 + n))) as FlashSummary,
    image: buf.slice(4 + n),
  };
}

/**
 * The Firmware page's environment over `host`; the patchkit wasm is loaded once (a failed load is tried again at the next use). `app` is the
 * Transfer app whose sessions the default modules install over (a function: the apps are built from the environments).
 */
export function createDesktopFirmwareEnv(
  host: Host,
  app: () => TransferApp,
  writer: Pick<LogWriter, 'logInput'>,
  emulator: Parameters<typeof createEmulatorFlash>[2],
  edition: Edition,
): FirmwareEnv {
  /** The sender needs no firmware or modules: an empty bundle. */
  const kit = senderKit(hostWasmSource(host));
  const rpc: FirmwareEnv['rpc'] = async (image, chunk) => (await kit()).rpcFlash(image, chunk);
  return {
    onPageLeave: createPageLeave(),
    emulatorFlash: createEmulatorFlash(host.rpc, rpc, emulator),
    async prepare(stock, restore, set = '') {
      const raw = new Uint8Array(await host.firmware.prepare(stock, { restore, set }));
      const { summary, image } = unpack(raw);
      return preparedFromSummary(summary, image);
    },
    systemPackage: hostSystemPackage(host.firmware),
    async sender(total) {
      return (await kit()).sender(total);
    },
    // the same state machine as the site, from the same wasm (the desktop app moves the bytes over midir)
    rpc,
    async saveImage(name, bytes) {
      return (await host.firmware.save(bytes, name)) ?? undefined;
    },
    log: (run) => writer.logInput(flashEntry(run)),
    defaultModules: createDesktopDefaultModules(app, edition),
  };
}
