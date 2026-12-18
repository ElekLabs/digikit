// `wb flash`: flash a device (or the emulator) and set it up the way the workbench does, so the runtime that comes back is not blind.
//
//     wb [--port SUB | --emu [--run-dir DIR]] flash FIRMWARE [--set NAME] [--restore] [--route rpc|menu] [--chunk N] [--yes] [--dry-run]
//                                                  [--modules ID,...] [--library DIR] [--format json|text]
//
// The flash is the patchkit flash (`dist/patchkit/patchkit flash`, packages/patchkit/src/flash_cli.rs: the same preflight, the same dry run that writes nothing, the
// system package written and activated after the restart). When it succeeds, the setup after the flash is the workbench's Provisioner over this device's session
// (packages/workbench-core/src/firmware/flash-setup.ts): the services on the card replaced by this checkout's build, the edition's default modules (digikit/debug
// among them) and `--modules` uploaded and verified, one restart, and then INFO and MODULES confirm the new boot and that the modules are loaded. The modules are
// the built ones of the library (`out/modules/<device>/`, or `--library DIR`: `nx run digikit/debug:pack` writes `dist/modules`). A restore (`--restore`) and a
// dry run stop after the flash: a stock image has no runtime to set up.
// A step that is refused or fails ends the command (exit 1) with its reason; nothing is retried. The flash itself stays done and the device stays usable.
//
// A hook for the shared log check (PR 1304): print the device's log through it here when it is on main (`logCheck(session)`), not a copy of its code.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import path from 'node:path';
import { DkNeeds } from '../../packages/workbench-core/src/modules/dkneeds.ts';
import { resolveEdition } from '../../packages/workbench-core/src/edition/host-edition.ts';
import { setupAfterFlash } from '../../packages/workbench-core/src/firmware/flash-setup.ts';
import { hostInstallDeps, loadHostLibrary } from '../../packages/workbench-core/src/modules/host-library.ts';
import { eventText } from '../../packages/workbench-core/src/transfer/transfer-core.ts';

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

/** The patchkit flash arguments: what the command line gave, and the target. */
export function flashArgs(firmware, opts, target) {
  const args = ['flash', firmware, ...target];
  for (const key of ['set', 'route', 'chunk']) if (opts[key] !== undefined) args.push(`--${key}`, String(opts[key]));
  for (const key of ['restore', 'dry-run', 'yes']) if (opts[key]) args.push(`--${key}`);
  return args;
}

export async function flashCommand({ host, root, firmware, opts, fail, connectReady, emuSocket }) {
  if (!firmware)
    fail('usage: wb flash FIRMWARE [--set NAME] [--restore] [--dry-run] [--yes] [--modules ID,...] [--library DIR]');
  const patchkit = path.join(root, 'dist/patchkit/patchkit');
  if (!existsSync(patchkit)) fail(`no ${patchkit} (build it: pnpm nx:pilot run patchkit:cli)`, 1);
  const dry = !!opts['dry-run'];
  const target = dry
    ? []
    : opts.emu
      ? ['--emulator', await emuSocket()]
      : ['--port', await exactPort(host, opts.port, fail)];
  const flashed = spawnSync(patchkit, flashArgs(firmware, opts, target), { cwd: root, stdio: 'inherit' });
  if (flashed.error) fail(`cannot run ${patchkit}: ${flashed.error.message}`, 1);
  if (flashed.status !== 0) return flashed.status ?? 1;
  if (dry || opts.restore) return 0;

  const emit = (e) => console.log(opts.format === 'text' ? eventText(e) : JSON.stringify(e));
  const say = (text) => console.log(`flash: ${text}`);
  const link = await connectReady(opts.emu ? 120_000 : 240_000);
  try {
    const session = link.session;
    // the runtime names its device (INFO's port id, as `transfer install` reads it): no Ping, which a stock identification needs
    const device = (await session.info()).port;
    const needs = await DkNeeds.create(new Uint8Array(await host.firmware.patchkitWasm()));
    // the library may not know which modules run on a device (the node host has no manifests): the install says so for one it has no build of
    const { edition } = await resolveEdition(host, () => true);
    const ids = [
      ...new Set([...edition.defaultModules(device), ...(opts.modules ? opts.modules.split(',').filter(Boolean) : [])]),
    ];
    const library = await loadHostLibrary(host.library, device, needs);
    say(`setting up ${device}: ${ids.join(', ') || 'no modules'}`);
    const result = await setupAfterFlash({
      session,
      device,
      ids,
      modules: library.modules,
      deps: hostInstallDeps(library, needs),
      reader: needs,
      limits: opts.emu ? { bootTimeoutMs: 600_000, loadedTimeoutMs: 120_000 } : {},
      emit,
      log: (entry) => say(`${entry.level === 'error' ? 'error: ' : ''}${entry.text}`),
      progress: (text) => say(text),
    });
    if (!result.ok) {
      console.error(`wb: flash setup failed at ${result.step}: ${result.message}`);
      console.error(
        'wb: the flash is done and the device is usable; fix the cause and run: wb transfer install ID... --restart',
      );
      return 1;
    }
    const { info, loaded, confirmed, replacedServices } = result;
    say(`runtime ${info.runtime}, image ${info.fw_id ?? 'unknown'}; services replaced: ${replacedServices.length}`);
    say(`loaded: ${loaded.join(', ') || 'none'}`);
    say(`confirmed: ${confirmed.map((id) => `${id} loaded`).join(', ') || 'no modules asked for'}`);
    return 0;
  } finally {
    await link.close();
  }
}
