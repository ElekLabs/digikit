// `wb transfer update`: the update without a flash; `--back`, the way back; `--remove-old`, Remove Old Files. The steps are the Transfer page's own.
//
//     wb (--port SUB | --emu [--run-dir DIR]) transfer update [--library DIR]
//     wb (--port SUB | --emu [--run-dir DIR]) transfer update --back [--yes]  (--yes: put it back although something happened since the update)
//     wb (--port SUB | --emu [--run-dir DIR]) transfer update --remove-old
//     wb (--port SUB | --emu [--run-dir DIR]) transfer update --again          (a package that did not start last time)
//
// The package is this checkout's (`patchkit-tools syspkg envelope`), the card files come from the modules packed from this checkout (`dist/modules/<device>/`;
// `--library DIR` overrides). The old system package and the old card files stay on the card until the next update, or `--remove-old`.
// A step that is refused or fails ends the command (exit 1) with its reason; the same command again completes the update.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { OPEN_UPDATE_TEXT } from '../../packages/workbench-core/src/card/kept-update.ts';
import { updateCardFiles } from '../../packages/workbench-core/src/card/update.ts';
import { removeOldFiles } from '../../packages/workbench-core/src/firmware/package-remove.ts';
import { restorePackage } from '../../packages/workbench-core/src/firmware/package-restore.ts';
import { updatePackage } from '../../packages/workbench-core/src/firmware/package-update.ts';
import { DkNeeds } from '../../packages/workbench-core/src/modules/dkneeds.ts';
import { hostInstallDeps, loadHostLibrary } from '../../packages/workbench-core/src/modules/host-library.ts';
import { PatchKit } from '../../packages/workbench-core/src/patch/patchkit-core.ts';
import { readSystemPackage } from '../../packages/workbench-core/src/runtime/system-package-source.ts';
import { eventText } from '../../packages/workbench-core/src/transfer/transfer-core.ts';

/** `text` with the commands of `wb` beside the buttons, where it says that an update is not complete. */
export const withUpdateCommands = (text) =>
  text.includes(OPEN_UPDATE_TEXT)
    ? `${text} On wb: transfer update, transfer update --back or transfer update --remove-old.`
    : text;

/** This checkout's system package in its envelope, read the way the Workbench reads it, with the Workbench's planner. */
async function checkoutPackage(host, root, fail) {
  const patchkit = path.join(root, 'dist/patchkit-tools/patchkit-tools');
  if (!existsSync(patchkit)) fail(`no ${patchkit} (build it: pnpm nx:pilot run patchkit-tools:cli)`, 1);
  const dir = mkdtempSync(path.join(tmpdir(), 'wb-update-'));
  try {
    const out = path.join(dir, 'envelope.bin');
    const made = spawnSync(patchkit, ['--root', root, 'syspkg', 'envelope', '--out', out], {
      stdio: ['ignore', 'ignore', 'inherit'],
    });
    if (made.status !== 0) fail('cannot build the system package of this checkout', 1);
    const envelope = new Uint8Array(readFileSync(out));
    const kit = await PatchKit.create(new Uint8Array(await host.firmware.patchkitWasm()), '{}');
    return await readSystemPackage(
      async () => envelope.buffer,
      async (input) => kit.systemPackagePlan(input),
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

export async function updateCommand({ host, root, session, opts, fail }) {
  const emit = (e) => console.log(opts.format === 'text' ? eventText(e) : JSON.stringify(e));
  const say = (text) => console.log(`update: ${text}`);
  const progress = (_fraction, text) => say(text);
  const on = { session, check: () => {}, progress };
  try {
    if (opts.back || opts.removeOld) {
      const proceed = async (warnings) => {
        if (opts.yes) for (const line of warnings) say(line);
        return !!opts.yes;
      };
      const done = await (opts.back ? restorePackage({ ...on, proceed }) : removeOldFiles(on));
      for (const line of done.lines) say(line);
      if (!done.warnings) return 0;
      say('To put it back anyway: transfer update --back --yes.');
      return 1;
    }
    const needs = await DkNeeds.create(new Uint8Array(await host.firmware.patchkitWasm()));
    const pkg = await checkoutPackage(host, root, fail);
    const device = (await session.info()).port;
    const library = await loadHostLibrary(host.library, device, needs);
    const cardStep = (brought, replacing) =>
      updateCardFiles({
        session,
        reader: needs,
        load: async () => ({ library: library.modules, failed: [], deps: hostInstallDeps(library, needs) }),
        brought,
        replacing,
        emit,
      });
    const done = await updatePackage({
      ...on,
      pkg,
      again: opts.again,
      updateCardFiles: (replacing) => cardStep(pkg, replacing),
      settleCardFiles: () => cardStep(),
    });
    for (const line of done.lines) say(line);
    if (done.didNotStart)
      say(
        'To put the old system package back: transfer update --back. To try this package again: transfer update --again.',
      );
    return done.flashNeeded === undefined && !done.didNotStart ? 0 : 1;
  } catch (e) {
    console.error(`wb: ${e.message}`);
    if (e.name === 'PackageNotStartedError') {
      const next = e.back ? 'transfer update --back' : 'transfer update';
      console.error(`wb: then run: ${next}`);
    }
    return 1;
  }
}
