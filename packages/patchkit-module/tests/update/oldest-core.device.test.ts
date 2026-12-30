import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { expect, test } from 'vitest';
import { fmtVersion } from '@digi/dk-session';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { serviceEntries } from '@digi/regression/runtime/card-builder.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { PATCHKIT_WASM, repoRoot } from '@digi/test-support';
import { patchkit } from '@digi/regression/runtime/patchkit.ts';
import { activateSystemPackage } from '../../../workbench-core/src/runtime/activate-system-package.ts';
import { readSystemPackage } from '../../../workbench-core/src/runtime/system-package-source.ts';
import { PatchKit } from '../../../workbench-core/src/patch/patchkit-core.ts';

/**
 * An update without a flash: the oldest core that the package lists (the `oldest` commit of its record in
 * syspkg/cores.toml) with today's package and services on the card.
 */

/** The oldest core of the device's list: the first entry. */
function oldestListed(device: string): string {
  const file = path.join(repoRoot(), 'packages/patchkit-module/src/syspkg/cores.toml');
  const lists = parse(fs.readFileSync(file, 'utf8')) as Record<string, { cores: string[] }>;
  return lists[device]!.cores[0]!;
}

/** The service ABI that a `.dks` was built against (header word 0x3c). */
const builtAbi = (file: string): number => fs.readFileSync(file).readUInt32BE(0x3c);

// `zero`: the daemon's DSP link responder reads its windows from what the modules build now, which the image of an old core is not.
// `uploads`: the lfo service writes its shapes to the store.
const options = { oldestCore: true, dsp: 'zero', uploads: true, symbols: CARD_SYMBOLS } as const;

cardRigs("the oldest listed core with today's package", options, (h) => {
  test('the Workbench installs it without a flash, and a service and the module that needs it run', async () => {
    const shape = h.mod('test/lfo-shape');
    const rt = await h.load('oldest-core', { modules: [shape], selection: [shape.name] });
    const { session } = rt;

    // the package in its envelope, and the planner the Workbench runs in the browser
    const envelope = path.join(h.artifacts, 'system-package.bin');
    await patchkit(['syspkg', 'envelope', '--out', envelope], {});
    const kit = await PatchKit.create(
      new Uint8Array(fs.readFileSync(path.join(repoRoot(), PATCHKIT_WASM))),
      '{"ports":[],"modules":[]}',
    );
    const pkg = await readSystemPackage(
      async () => new Uint8Array(fs.readFileSync(envelope)).buffer,
      async (input) => kit.systemPackagePlan(input),
    );

    await h.usb(rt, async (dk) => {
      const info = await dk.info();
      // a release without the record is listed by its version, a later core by its name
      expect(info.core_name ?? fmtVersion(info.runtime), 'the core is the oldest of the list').toBe(
        oldestListed(h.device),
      );
      expect(info.safe_mode, 'not safe mode').toBe(false);
      expect(info.package?.runtime, "the package's identity is today's").toBe(pkg.runtime);
      const [service] = serviceEntries(h.device, [shape.file]);
      expect(info.package?.svcAbi, "and its service ABI that of today's services").toBe(builtAbi(service!.file));

      const loaded = await dk.loaded();
      expect(
        loaded.modules.map((m) => m.name),
        'the module is loaded',
      ).toEqual(['test/lfo-shape']);
      expect(
        loaded.services?.map((s) => s.name),
        'and the service it needs',
      ).toContain('core/services/lfo');

      // the rule, in the Workbench's own step: the package on the card is the one it has, and it asks for no flash
      expect(await activateSystemPackage(dk, pkg, { check: () => {} }), 'nothing to write, no refusal').toBe(false);
    });
    await session.expectNoFault('the old core with the new package');
  }, 600_000);
});
