// `wb flash`: flash a device (or the emulator) and set it up the way the workbench does, so the runtime that comes back is not blind.
//
//     wb [--port SUB | --emu [--run-dir DIR]] flash FIRMWARE [--set NAME] [--restore] [--route rpc|menu] [--chunk N] [--yes] [--dry-run]
//                                                  [--modules ID,...] [--library DIR] [--format json|text]
//
// The flash is the patchkit flash (`dist/patchkit-tools/patchkit-tools flash`, packages/patchkit-tools/src/flash_cli.rs: the same preflight, the same dry run that writes nothing). It does
// not write the system package here (`--package-out`): the Provisioner writes it after the card files. When the flash succeeds, the setup after the flash is the workbench's Provisioner over this device's session
// (packages/workbench-core/src/firmware/flash-setup.ts): the services and digikit's modules on the card replaced by this checkout's build, the package written, the edition's default modules (digikit/debug
// among them) and `--modules` uploaded and verified, one restart, and then INFO and MODULES confirm the new boot and that the modules are loaded. The modules are
// the ones packed from this checkout (`dist/modules/<device>/`: `mise run flash` packs them first; `--library DIR` overrides). A restore (`--restore`) and a
// dry run stop after the flash: a stock image has no runtime to set up.
// A step that is refused or fails ends the command (exit 1) with its reason; nothing is retried. The flash itself stays done and the device stays usable.
//
// A hook for the shared log check (PR 1304): print the device's log through it here when it is on main (`logCheck(session)`), not a copy of its code.
import { spawnSync } from 'node:child_process';
import { existsSync, globSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { DkNeeds } from '../../packages/workbench-core/src/modules/dkneeds.ts';
import { resolveEdition } from '../../packages/workbench-core/src/edition/host-edition.ts';
import { setupAfterFlash } from '../../packages/workbench-core/src/firmware/flash-setup.ts';
import { PatchKit } from '../../packages/workbench-core/src/patch/patchkit-core.ts';
import { readSystemPackage } from '../../packages/workbench-core/src/runtime/system-package-source.ts';
import { readBootSelection } from '../../packages/workbench-core/src/transfer/boot-selection.ts';
import { supportsIn } from '../../packages/workbench-core/src/library/manifest.ts';
import { hostInstallDeps, loadHostLibrary } from '../../packages/workbench-core/src/modules/host-library.ts';
import { eventText } from '../../packages/workbench-core/src/transfer/transfer-core.ts';
import { withUpdateCommands } from './wb_update.mjs';

/** The exact name of the MIDI port `sub` names; patchkit takes a whole name, wb a part of it. */
async function exactPort(host, sub, fail) {
  const names = await host.ports.midi.ports();
  const found = names.filter((n) => n.includes(sub));
  if (found.length === 1) return found[0];
  fail(
    found.length
      ? `--port ${JSON.stringify(sub)} names ${found.length} MIDI ports (${found.join(', ')}): name one`
      : `no MIDI port has ${JSON.stringify(sub)} in its name (wb ports lists them)`,
    1,
  );
}

/** The `patchkit-tools flash` arguments: what the command line gave, and the target. */
export function flashArgs(firmware, opts, target) {
  const args = ['flash', firmware, ...target];
  for (const key of ['set', 'route', 'chunk']) if (opts[key] !== undefined) args.push(`--${key}`, String(opts[key]));
  for (const key of ['restore', 'dry-run', 'yes']) if (opts[key]) args.push(`--${key}`);
  return args;
}

/** The boot selection of the target before the flash; unknown where no runtime answers. */
async function selectionBefore(peek) {
  try {
    const link = await peek();
    try {
      await link.session.probe((q) => link.session.info(q));
      return await readBootSelection(link.session);
    } finally {
      await link.close();
    }
  } catch (e) {
    return { kind: 'unknown', why: String(e?.message ?? e) };
  }
}

export async function flashCommand({ host, root, firmware, opts, fail, connectReady, peek, emuSocket }) {
  if (!firmware)
    fail('usage: wb flash FIRMWARE [--set NAME] [--restore] [--dry-run] [--yes] [--modules ID,...] [--library DIR]');
  const patchkit = path.join(root, 'dist/patchkit-tools/patchkit-tools');
  if (!existsSync(patchkit)) fail(`no ${patchkit} (build it: pnpm nx:pilot run patchkit-tools:cli)`, 1);
  const dry = !!opts['dry-run'];
  if (!dry && !opts.emu && !opts.port) fail('flash needs --port SUB or --emu');
  const target = dry
    ? []
    : opts.emu
      ? ['--emulator', await emuSocket()]
      : ['--port', await exactPort(host, opts.port, fail)];
  const setUp = !dry && !opts.restore;
  const before = setUp ? await selectionBefore(peek) : undefined;
  const dir = setUp ? mkdtempSync(path.join(tmpdir(), 'wb-flash-')) : undefined;
  const packageFile = dir && path.join(dir, 'system.bin');
  let envelope;
  try {
    const args = [...flashArgs(firmware, opts, target), ...(packageFile ? ['--package-out', packageFile] : [])];
    const flashed = spawnSync(patchkit, args, { cwd: root, stdio: 'inherit' });
    if (flashed.error) fail(`cannot run ${patchkit}: ${flashed.error.message}`, 1);
    if (flashed.status !== 0) return flashed.status ?? 1;
    if (!setUp) return 0;
    if (existsSync(packageFile)) envelope = new Uint8Array(readFileSync(packageFile));
  } finally {
    if (dir) rmSync(dir, { recursive: true, force: true });
  }

  const emit = (e) => console.log(opts.format === 'text' ? eventText(e) : JSON.stringify(e));
  const say = (text) => console.log(`flash: ${text}`);
  const link = await connectReady(opts.emu ? 120_000 : 240_000);
  try {
    const session = link.session;
    // the runtime names its device (INFO's port id, as `transfer install` reads it): no Ping, which a stock identification needs
    const device = (await session.info()).port;
    const needs = await DkNeeds.create(new Uint8Array(await host.firmware.patchkitWasm()));
    // the defaults a device gets are the edition's list cut by the manifests' devices: the desktop's rule (`supportsIn`), over the repository's module.toml files;
    // `--modules` ids are not cut, so a wrong id stays loud
    const texts = globSync('modules/*/*/*/module.toml', { cwd: root }).map((f) =>
      readFileSync(path.join(root, f), 'utf8'),
    );
    const { edition } = await resolveEdition(host, (id, dev) => supportsIn(texts, id, dev));
    const ids = [
      ...new Set([...edition.defaultModules(device), ...(opts.modules ? opts.modules.split(',').filter(Boolean) : [])]),
    ];
    const library = await loadHostLibrary(host.library, device, needs);
    const kit = envelope && (await PatchKit.create(new Uint8Array(await host.firmware.patchkitWasm()), '{}'));
    const systemPackage =
      kit &&
      (await readSystemPackage(
        async () => envelope.buffer,
        async (input) => kit.systemPackagePlan(input),
      ));
    say(`setting up ${device}: ${ids.join(', ') || 'no modules'}`);
    const result = await setupAfterFlash({
      session,
      device,
      ids,
      modules: library.modules,
      deps: hostInstallDeps(library, needs),
      reader: needs,
      systemPackage,
      before,
      limits: opts.emu ? { bootTimeoutMs: 600_000, loadedTimeoutMs: 120_000 } : {},
      emit,
      log: (entry) => say(`${entry.level === 'error' ? 'error: ' : ''}${entry.text}`),
      progress: (text) => say(text),
    });
    if (!result.ok) {
      console.error(`wb: flash setup failed at ${result.step}: ${withUpdateCommands(result.message)}`);
      const again = result.step === 'setup' ? `flash ${firmware}` : 'transfer install ID... --restart';
      console.error(
        `wb: the flash is done and the device is usable; fix the cause and run: wb ${opts.emu ? '--emu' : `--port ${opts.port}`} ${again}`,
      );
      // the link of this run is the bridge opened after the flash: restartDevice (restart-device.ts) restarts and waits over that same session and does not look the port up
      // again, and dkmidi opens its port once (packages/dkmidi/src/main.rs), so a port that came back under another name is not found by this run
      if (!opts.emu) console.error('wb: if the device re-enumerated during the setup, reconnect and run: wb info');
      return 1;
    }
    const { info, loaded, confirmed, written, lines } = result;
    for (const line of lines) say(withUpdateCommands(line));
    say(`runtime ${info.runtime}, image ${info.fw_id ?? 'unknown'}; card files written: ${written.length}`);
    say(`loaded: ${loaded.join(', ') || 'none'}`);
    say(`confirmed: ${confirmed.map((id) => `${id} loaded`).join(', ') || 'no modules asked for'}`);
    return 0;
  } finally {
    await link.close();
  }
}
