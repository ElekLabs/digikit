import { runtimeVersion } from '@digi/regression/runtime/upload-kit.ts';
import fs from 'node:fs';
import { expect, test } from 'vitest';
import { hasCap, RUNTIME_SERVICE_NAMES, RuntimeEvents } from '@digi/dk-session';
import { libraryModuleOf, nodeHeaderReader } from '@digi/test-support';
import { planCard } from '@digi/workbench-core/firmware/card-plan.ts';
import { nameHash } from '@digi/workbench-core/modules/services.ts';
import { SYSTEM_PACKAGE_PATH } from '@digi/workbench-core/runtime/system-package.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { systemPackageFile } from '@digi/regression/runtime/system-package.ts';

/**
 * A fresh workspace's card is prepared before its first boot (`planCard`: the system package, the default modules and the selection that enables them), so the
 * runtime loads them at that one boot. What only the firmware shows: the files of the plan, put on a card as the host writes them, are all the first boot needs:
 * the system package answers the package commands, every default module is ACTIVE, and no restart came after the boot (the log of the boot holds the only
 * BOOT_START). That the host writes these files into the card it builds is a Rust test of the desktop crate (`workspace::prepared`).
 */

// the debug module is the rig's own (its log says when the boot is through); the plan holds a default module that needs no service
const DEFAULTS = ['test/c-demo'];

cardRigs('a card prepared before its first boot', { dsp: 'zero', roots: RT, symbols: [...CARD_SYMBOLS] }, (h) => {
  test('the plan of the defaults is a card that boots once with the package active and every default module loaded', async () => {
    const debug = h.mod(DEBUG_MODULE);
    const files = DEFAULTS.map((id) => h.mod(id));
    const reader = nodeHeaderReader();
    const library = await Promise.all(DEFAULTS.map((id, i) => libraryModuleOf(reader, id, files[i]!.file)));
    const bytes = new Uint8Array(fs.readFileSync(systemPackageFile()));
    const plan = await planCard(
      {
        device: h.device,
        defaults: true,
        systemPackage: { read: async () => ({ runtime: runtimeVersion(), bytes, plan: async () => [] }), identity: { device: h.device } },
      },
      { ticked: () => DEFAULTS },
      {
        library,
        failures: {},
        deps: { services: [], ports: [], runtimeIdentity: () => ({ version: runtimeVersion(), fingerprint: null, fw: null }), runtimeServices: new Set(RUNTIME_SERVICE_NAMES.map(nameHash)) },
        reader,
        identity: { version: runtimeVersion(), fingerprint: null, fw: null },
        loaded: [],
      },
    );
    expect(plan.files[0]?.path).toBe(SYSTEM_PACKAGE_PATH);
    const modules = plan.files.slice(1).map((f, i) => ({ name: f.path, file: files[i]!.file }));
    const rt = await h.load('prepared', { modules: [debug, ...modules], seedSelection: [debug.name, ...plan.selection] });

    await h.usb(rt, async (dk) => {
      const events = new RuntimeEvents(dk, dk.clock);
      await events.listen({ fromBoot: true });
      await events.untilModulesActive(DEFAULTS.length + 1, { withinMs: 120_000, dsp: false });
      // `boots` counts the boots that followed the first one the cursor read
      expect(events.boots, 'no restart after the boot the card started with').toBe(0);
      const rows = await dk.loadStates();
      expect(rows.map((m) => m.state), 'every default module is loaded by that boot').toEqual(['ACTIVE', ...DEFAULTS.map(() => 'ACTIVE')]);
      expect(hasCap(await dk.info(), 'MODULES'), 'the system package answers the package commands').toBe(true);
      expect((await dk.modules()).length, 'and lists the modules of the boot').toBeGreaterThanOrEqual(DEFAULTS.length + 1);
    });
    const info = await bootInfo(rt.session, h.plan);
    expect([info.safe, info.count], 'no safe mode, one row for the debug module and each default').toEqual([0, DEFAULTS.length + 1]);
  });
});
