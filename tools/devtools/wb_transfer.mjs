// The Transfer commands of wb (tools/devtools/wb.mjs): the Transfer pane's install and delete, through the pane's own code
// (packages/workbench-core/src/modules/dktransfer.ts). `install` resolves the services each module needs and uploads them as built, with the port file of
// the device's firmware, before the modules; `delete` takes the services no remaining module needs along with the modules. No child process.
//
//     wb (--port SUB | --emu [--run-dir DIR]) transfer install ID... [--restart [--replace-selection]] [--library DIR]
//     wb (--port SUB | --emu [--run-dir DIR]) transfer reload PATH...
//     wb (--port SUB | --emu [--run-dir DIR]) transfer load PATH...
//     wb (--port SUB | --emu [--run-dir DIR]) transfer unload PATH...
//     wb (--port SUB | --emu [--run-dir DIR]) transfer update [--back | --remove-old | --again]   (wb_update.mjs)
//     wb (--port SUB | --emu [--run-dir DIR]) transfer restart
//     wb (--port SUB | --emu [--run-dir DIR]) transfer delete PATH...
//
// `reload`, `load` and `unload` change the loaded modules without a boot (the files are on the card already: `install` puts them there; an unload only names the module by its
// path and leaves the file). Each exits 1 when a path was refused (nothing changed) or failed.
// Every command needs a target on the command line (wb_target.mjs): the default MIDI port of wb is not taken.
// ID is a module id of the library (`out/modules/<device>/`, `dist/modules/<device>/` for the `.dks` services); PATH is a card path (`modules/pluck.dkm`).
// A service goes on the card as built (`dist/modules/<device>/<name>.dks`) with the port file of the device's firmware (`dist/ports/<device>-<version>.dkport`, `patchkit:ports`),
// the one whose FW item equals the device's `fw_id`; with none, a module that needs a service is refused (this firmware version is not supported yet).
// `--restart` then adds the installed modules to the device's boot selection (the modules already selected stay; `--replace-selection` makes the selection exactly these), restarts the device, waits for the boot and checks that MODULES lists them (exit 1 when
// one is missing). `restart` alone restarts with the selection the device has. `--library DIR` reads the `.dkm` files from DIR/<device>/ instead of out/modules/<device>/. One JSON object per event, like the pane's progress (`--format text` prints the pane's lines).
import { mayReplaceFiles } from '../../packages/workbench-core/src/firmware/update-record.ts';
import { DkNeeds } from '../../packages/workbench-core/src/modules/dkneeds.ts';
import {
  deleteFiles,
  install,
  liveModules,
  reloadModules,
  restartDevice,
} from '../../packages/workbench-core/src/modules/dktransfer.ts';
import { hostInstallDeps, loadHostLibrary } from '../../packages/workbench-core/src/modules/host-library.ts';
import { addToBootSelection, addToSelection } from '../../packages/workbench-core/src/transfer/boot-selection.ts';
import { eventText, notInstalled } from '../../packages/workbench-core/src/transfer/transfer-core.ts';
import { targetError } from './wb_target.mjs';
import { updateCommand } from './wb_update.mjs';

/**
 * `wb transfer` from the command line: it can delete files and restart, so it needs a target on the command line. Refused before anything is
 * opened. `withSession` opens the target and runs its argument on the session.
 */
export async function transferCli({ portGiven, withSession, ...command }) {
  const refused = targetError('transfer commands', command.opts, portGiven);
  if (refused) command.fail(refused);
  let status = 0;
  await withSession(async (session) => {
    status = await transferCommand({ ...command, session });
  });
  return status;
}

export async function transferCommand({ host, root, session, sub, rest, opts, fail }) {
  // an emulator on a busy host boots slowly in real time (DN2 more than DT2)
  const bootTimeoutMs = opts.emu ? 600_000 : undefined;
  const emit = (e) => console.log(opts.format === 'text' ? eventText(e) : JSON.stringify(e));
  if (sub === 'delete') {
    if (rest.length === 0) fail('transfer delete needs card paths');
    await deleteFiles(session, await DkNeeds.create(new Uint8Array(await host.firmware.patchkitWasm())), rest, emit);
    return 0;
  }
  if (sub === 'update') return updateCommand({ host, root, session, opts, fail });
  if (sub === 'restart') {
    const { loaded } = await restartDevice(session, emit, {
      bootTimeoutMs,
      loadedTimeoutMs: bootTimeoutMs ? 120_000 : undefined,
    });
    emit({ event: 'loaded', loaded, missing: [] });
    return 0;
  }
  if (sub === 'load' || sub === 'unload') {
    // the file of a load is on the card (wb transfer install); an unload leaves its file there: the module is not loaded until `load` or a restart that selects it
    if (rest.length === 0) fail(`transfer ${sub} needs card paths`);
    const { refused, failed } = await liveModules(session, sub, rest, emit);
    for (const r of refused)
      console.error(
        r.result === -87
          ? `wb: ${r.path} was not ${sub}ed: the DSP loader holds a module it could not release. Restart the device (wb transfer restart, with the same target)`
          : `wb: ${r.path} was not ${sub}ed (status ${r.result}); nothing changed`,
      );
    for (const r of failed)
      console.error(`wb: the ${sub} of ${r.path} failed (status ${r.result}); the module is not loaded`);
    return refused.length + failed.length ? 1 : 0;
  }
  if (sub === 'reload') {
    // the new files are on the card already (wb transfer install): reload the loaded modules without a boot
    if (rest.length === 0) fail('transfer reload needs card paths');
    const { refused, failed } = await reloadModules(session, rest, emit);
    for (const r of refused)
      console.error(
        r.result === -87
          ? `wb: ${r.path} was not reloaded: the DSP loader holds a module it could not release. Restart the device (wb transfer restart, with the same target)`
          : `wb: ${r.path} was not reloaded (status ${r.result}); the old module still runs`,
      );
    for (const r of failed)
      console.error(
        `wb: the reload of ${r.path} failed after the old module was removed (status ${r.result}); the module is not loaded`,
      );
    return refused.length + failed.length ? 1 : 0;
  }
  if (sub !== 'install' || rest.length === 0)
    fail(
      'usage: wb transfer install ID... [--restart] [--reload] | wb transfer reload|load|unload PATH... | wb transfer restart | wb transfer delete PATH...',
    );
  const info = await session.info();
  const wasm = new Uint8Array(await host.firmware.patchkitWasm());
  const needs = await DkNeeds.create(wasm);
  const library = await loadHostLibrary(host.library, info.port, needs);
  const { modules } = library;
  const deps = { ...hostInstallDeps(library, needs), mayReplace: mayReplaceFiles(session) };
  const r = await install(session, needs, rest, modules, emit, deps);
  const left = new Set(notInstalled(r));
  const chosen = rest.filter((id) => !left.has(id));
  // nothing installed, or a module path holds another file: exit 1
  if (!opts.restart && !opts.reload) return chosen.length === 0 || r.conflicts ? 1 : 0;
  if (chosen.length === 0) return 1;
  const chosenPaths = chosen.map((id) => modules.find((m) => m.id === id).path);
  // the selection is what the next boot loads: the chosen modules are added to it (`--replace-selection`: it is exactly these), whether they are reloaded now or restarted
  const replace = !!opts['replace-selection'];
  if (replace) await session.select(chosenPaths);
  else {
    const added = await addToSelection(session, chosenPaths);
    if (added.kind === 'blocked') {
      console.error(`wb: ${added.reason}`);
      return 1;
    }
  }
  let toBoot = chosen;
  if (opts.reload) {
    // a module that is loaded and can be reloaded is swapped without a boot. The others go through the restart below, which loads the selection: a module that was refused
    // (not loaded, the transport plays, a key was dropped; the old one still ran) and one whose reload failed after the old one was removed (it is not loaded now); the events say which
    const { refused, failed } = await reloadModules(session, chosenPaths, emit);
    const back = new Set([...refused, ...failed].map((f) => f.path));
    toBoot = chosen.filter((id) => back.has(modules.find((m) => m.id === id).path));
    if (toBoot.length === 0) return 0;
  }
  const sel = await addToBootSelection(session, chosenPaths, {
    emit,
    replace,
    bootTimeoutMs,
    loadedTimeoutMs: bootTimeoutMs ? 120_000 : undefined,
  });
  // `missing` is the runtime's own verdict (LOADS, with the reason of each); its replies come along for a diagnosis
  const missing = sel.failed;
  emit({
    event: 'loaded',
    loaded: sel.loaded,
    missing,
    selection: sel.selection,
    ...(missing.length ? { loads: sel.loads, modules: sel.modules } : {}),
  });
  return missing.length ? 1 : 0;
}
