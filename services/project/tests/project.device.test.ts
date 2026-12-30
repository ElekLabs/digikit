import { crc32 } from 'node:zlib';
import { expect, test } from 'vitest';
import { createModuleClient, type ModuleFileClient, type ServiceClient } from '@digi/module-ui';
import { createDeviceModuleChannel } from '../../../packages/workbench-core/src/module-ui/device-module-channel.ts';
import { deviceQueryChannel } from '../../../packages/workbench-core/src/module-ui/device-queries.ts';
import { deviceSettingsChannel } from '../../../packages/workbench-core/src/module-ui/device-settings.ts';
import { ProjectUser } from '../../../tests/fixtures/modules/project-user/workbench/gen/project_user_pb.js';
import { pollUntil, word } from '@digi/test-support';
import { currentRecord } from '@digi/regression/runtime/card-record.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { BOOT_RELOADS_AT } from '@digi/regression/runtime/guest-mailbox.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import {
  clearProject,
  copyPasteProject,
  dkpOf,
  E_SET_NOKEY,
  idHash,
  loadProject,
  ProjectLog,
  projectPaths,
  readStoreFile,
  renameProject,
  saveProjectAs,
  savePanelProject,
  slotFile,
  unloadLive,
  type ProtocolRun,
} from '@digi/regression/runtime/project-kit.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { shot } from '@digi/regression/runtime/fx-session.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/**
 * The `project` service on a card (docs/design/digikit-project.md): the file of a project follows the stock project menus. `test/project-user` keeps one setting that the test
 * puts and reads by service commands; the project's own value is then the one in the file. One session per device runs the cases in order (the state carries on). The
 * cases wait on the service's events (PROJECT_LOADED, PROJECT_SAVED, PROJECT_MODULE) and on the store, plus a short settle in emulated time after each stock dialog (`DIALOG_MS` in project-kit.ts).
 *
 * The panel flows (`savePanelProject`, `saveProjectAs`, `loadProject`, `renameProject`, `copyPasteProject`, `clearProject` of project-kit.ts) follow the stock menus as seen on
 * screen; `from` is the current project's slot, where the lists open.
 */

type ProjectUserClient = ServiceClient<typeof ProjectUser>;
const unused = async (): Promise<never> => {
  throw new Error('this test uses no module files');
};
const noFiles: ModuleFileClient = { list: unused, read: unused, send: unused, remove: unused };

const USER = 'test/project-user';
const SINE = 'test/sine';
const DEBUG = 'digikit/debug';
/** The slots of the cases (the firmware's numbers, as in the events; the list shows slot 0 as 001): the first project, the second project, the pasted copy. */
const SLOT_FIRST = 0;
const SLOT_SECOND = 1;
const SLOT_COPY = 2;
/** The values the cases put under the module's key, as 32-bit words. */
const VALUE_A = 0xa1;
const VALUE_B = 0xb2;
/** The service commands of the fixture: put the body under the key, and read what the module's `init` read (see project-user.c). */
const CMD_PUT = 0x38;
const CMD_READ = 0x39;
/** The stable period of the card's selection record (DSP blocks): short, so a restart ends it within the test. */
const STABLE_BLOCKS = 300;
/** Emulated-time bound of a wait on the store or on a module's reload. */
const WITHIN_MS = 30_000;
/** The folder of the archive. */
const ARCHIVE = 'projects/archive/';

const word32 = (v: number) => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(v);
  return b;
};
const nameOfFile = (path: string) => /^projects\/\d{3}-(.*)\.dkp$/.exec(path)![1]!;
const hex8 = (v: number) => (v >>> 0).toString(16).padStart(8, '0');

cardRigs(
  'project service',
  {
    dsp: 'link',
    roots: RT,
    symbols: CARD_SYMBOLS,
    initial: () => ({}),
    project: true,
    uploads: true,
    relaxFs: true,
    // The stock rename of the current project holds the main loop about 1.05 s (seen on the emulator before any digikit code runs: the service has no rename hook);
    // the watchdog's 1 s default would report that stock pause as a stall. Longer pauses still fail.
    stallMs: 2000,
  },
  (run: CardRig) => {
    const spec = () => ({
      modules: [DEBUG, USER, SINE],
      selection: [DEBUG, USER, SINE].map((id) => run.mod(id).name),
      stableBlocks: STABLE_BLOCKS,
    });
    const usbOf =
      (rt: TestRuntime): ProtocolRun =>
      (f) =>
        run.usb(rt, f);

    /** What the fixture module reports, or null while it is not loaded (the request is refused then). */
    let lastRefusal = '';
    async function userState(rt: TestRuntime) {
      try {
        const r = await run.usb(rt, (dk) => dk.request(CMD_READ));
        if (r.status !== 0) {
          lastRefusal = `status ${r.status}`;
          return null;
        }
        const b = Buffer.from(r.body);
        return { initRc: b.readInt32BE(0), puts: b.readUInt32BE(4), putRc: b.readInt32BE(8), value: b.readUInt32BE(12), status: b.readUInt32BE(28) };
      } catch (e) {
        lastRefusal = String(e);
        return null;
      }
    }
    /** The fixture's state once it answers (it may still be starting). */
    const loadedState = async (rt: TestRuntime) =>
      (await pollUntil(rt.clock, () => userState(rt), (s) => s !== null, {
        withinMs: WITHIN_MS,
        message: () => `${USER} answers its read command (last: ${lastRefusal})`,
      }))!;
    /** The module puts `value` under its key (the UI task runs it) and says so. */
    async function putValue(rt: TestRuntime, value: number): Promise<void> {
      const before = await pollUntil(rt.clock, () => userState(rt), (s) => s !== null, {
        withinMs: WITHIN_MS,
        message: `${USER} is loaded`,
      });
      const reply = await run.usb(rt, (dk) => dk.request(CMD_PUT, word32(value)));
      expect(reply.status, 'the put is queued').toBe(0);
      const after = await pollUntil(rt.clock, () => userState(rt), (s) => s !== null && s.puts > before!.puts, {
        withinMs: WITHIN_MS,
        message: 'the put ran',
      });
      expect(after!.putRc, 'the put was taken').toBe(0);
    }
    /** The module was (re)loaded and its `init` read `value` under its key: the project's own value is in the overlay. */
    async function expectSeen(rt: TestRuntime, value: number, why: string): Promise<void> {
      const s = await pollUntil(rt.clock, () => userState(rt), (v) => v?.initRc === 4 && v.value === value, {
        withinMs: WITHIN_MS,
        message: `${why}: ${USER} read 0x${value.toString(16)}`,
      });
      expect(s, why).toMatchObject({ initRc: 4, value });
    }
    /** BootSummary.reloads: moves when a live job finished. */
    const reloadsAt = (rt: TestRuntime) => word(rt.session, planSymbol(run.plan, 'DKRT_BOOT') + BOOT_RELOADS_AT);
    /** The files of the store below `projects/` that are project files (not the archive's folder). */
    const dkpPaths = async (rt: TestRuntime) => (await projectPaths(usbOf(rt))).filter((p) => p.endsWith('.dkp'));
    /** The event with its slot, bytes and result checked: a save or a load that has data. */
    const expectSaved = (e: { args: number[] }, slot: number, why: string) => {
      expect(e.args[0], `${why}: the slot`).toBe(slot);
      expect(e.args[1], `${why}: the file has bytes`).toBeGreaterThan(0);
      expect(e.args[3], `${why}: the result is ok`).toBe(0);
    };
    const expectNoIgnored = (log: ProjectLog, since: number, why: string) =>
      expect(log.all('PROJECT_IGNORED', () => true, since), `${why}: no file was ignored`).toEqual([]);

    test(
      'a project follows the stock menus: first project, save, save as, load, restore of a machine, rename, copy, clear',
      async () => {
        const rt = await run.load('project', spec());
        const usb = usbOf(rt);
        const modulePath = run.mod(SINE).name;
        const log = await ProjectLog.openBoot(usb, rt.clock, [USER]);

        // C: the boot's stock project is in no slot (the card holds no saved project): the service does nothing, no project event, the module is not reloaded
        await log.until('STABLE', () => true, { what: 'STABLE at the start' });
        expect(log.all('PROJECT_LOADED').concat(log.all('PROJECT_IGNORED'), log.all('PROJECT_SAVED')), 'C: no project event at the start').toEqual([]);
        expect(await reloadsAt(rt), 'C: no module was reloaded').toBe(0);
        expect((await run.usb(rt, (dk) => dk.modules())).map((m) => m.name), `C: the fixture and the machine are loaded (loads: ${JSON.stringify(log.all('MOD_LOAD').map((e) => e.fields))}; commits: ${JSON.stringify(log.all('MODULE_COMMIT').map((e) => e.fields))})`).toEqual(expect.arrayContaining([USER, SINE]));
        expect((await loadedState(rt)).initRc, 'C: the module found no value').toBe(E_SET_NOKEY);
        expect(await dkpPaths(rt), 'C: no project file yet').toEqual([]);

        const artifacts = liveArtifacts(rt.session, 'project-service');
        const snap = (tag: string) => shot(rt.session, artifacts, tag);

        await rt.session.expectNoFault('after case C');
        // A: the first save gives the project its slot (a value put before that is the settings record's alone); a value, a second save: the file of the slot holds it
        // the first save of the new project takes its name from the name editor: the file has the name that the save wrote, not the one the project had before
        expectSaved((await saveProjectAs(rt, SLOT_FIRST, { events: log, randomName: true }))!, SLOT_FIRST, 'A first save');
        expect(nameOfFile(slotFile(await dkpPaths(rt), SLOT_FIRST)!), 'A: the file has the name from the editor').not.toBe('NEW PROJECT');
        await putValue(rt, VALUE_A);
        expectSaved((await savePanelProject(rt, { events: log, from: SLOT_FIRST }))!, SLOT_FIRST, 'A save with the value');
        await snap('a-saved');
        const afterA = await dkpPaths(rt);
        const first = slotFile(afterA, SLOT_FIRST);
        expect(first, `A: projects/001-<name>.dkp is in ${JSON.stringify(afterA)}`).toBeDefined();
        const name = nameOfFile(first!);

        await rt.session.expectNoFault('after case A');
        // B: another value, save as slot 2; then load slot 1: the module reads the first value again
        await putValue(rt, VALUE_B);
        await snap('b-before-save-as');
        expectSaved(
          (await saveProjectAs(rt, SLOT_SECOND, { events: log, from: SLOT_FIRST }).catch(async (e: Error) => {
            await snap('b-failed');
            throw e;
          }))!,
          SLOT_SECOND,
          'B save as',
        );
        const afterB = await dkpPaths(rt);
        expect(slotFile(afterB, SLOT_SECOND), `B: slot 2 has its file in ${JSON.stringify(afterB)}`).toBeDefined();
        expect(slotFile(afterB, SLOT_FIRST), 'B: the file of slot 1 stays').toBe(first);
        const loadedB = await loadProject(rt, SLOT_FIRST, { events: log, from: SLOT_SECOND, saved: [SLOT_FIRST, SLOT_SECOND] });
        expect(loadedB!.args[0], 'B: slot 1 was loaded').toBe(SLOT_FIRST);
        expect(loadedB!.args[1], 'B: its file has bytes').toBeGreaterThan(0);
        await expectSeen(rt, VALUE_A, 'B: after the load of slot 1');

        await rt.session.expectNoFault('after case B');
        // D: the machine is unloaded, slot 2 is loaded: the service loads it again, keeps it in the selection, and the module reads the second value
        await unloadLive(rt, usb, run.plan, modulePath);
        expect((await run.usb(rt, (dk) => dk.modules())).map((m) => m.name), 'D: the machine is gone').not.toContain(SINE);
        const sinceD = await log.mark();
        await log.raise();
        await loadProject(rt, SLOT_SECOND, { events: log, from: SLOT_FIRST, saved: [SLOT_FIRST, SLOT_SECOND] });
        const sineHash = idHash(SINE);
        const isSine = (what: number) => (e: { args: number[] }) => e.args[1] === what && e.args[4]! >>> 0 === sineHash;
        await log.until('PROJECT_MODULE', isSine(1), { since: sinceD, what: 'PROJECT_MODULE queued for the machine' });
        const done = await log.until('PROJECT_MODULE', isSine(2), { since: sinceD, what: 'PROJECT_MODULE done for the machine' });
        expect(done.args[2], 'D: the machine was added to the selection').toBe(0);
        expect((await run.usb(rt, (dk) => dk.modules())).map((m) => m.name), 'D: the machine is loaded').toContain(SINE);
        expect(currentRecord(await run.records())?.paths, 'D: it is in the saved selection').toContain(modulePath);
        await log.raise();
        await expectSeen(rt, VALUE_B, 'D: after the load of slot 2');
        expectNoIgnored(log, 0, 'D');

        await rt.session.expectNoFault('after case D');
        // F: rename the current project (slot 2), then save: the file follows the name, it is no new project (nothing archived)
        const oldPath = slotFile(await dkpPaths(rt), SLOT_SECOND)!;
        await renameProject(rt, SLOT_SECOND);
        const sinceF = await log.mark();
        expectSaved((await savePanelProject(rt, { events: log, from: SLOT_SECOND }))!, SLOT_SECOND, 'F save after rename');
        const afterF = await dkpPaths(rt);
        const renamed = slotFile(afterF, SLOT_SECOND);
        expect(renamed, `F: slot 2 has a file in ${JSON.stringify(afterF)}`).toBeDefined();
        expect(renamed, 'F: the file has the new name').not.toBe(oldPath);
        expect(afterF, 'F: the old name is gone').not.toContain(oldPath);
        expect(afterF.filter((p) => p.startsWith(ARCHIVE)), `F: nothing was archived (files ${JSON.stringify(afterF)}; events ${log.summary(sinceF)})`).toEqual([]);
        expectNoIgnored(log, sinceF, 'F');

        await rt.session.expectNoFault('after case F');
        // I: load the open project again (slot 2, saved by F): the stock load gives it a new live stamp with the same slot, so the service reads its file again. The value put since
        // the save differs from the file's, so the fixture is reloaded and its `init` reads the saved one. The reload is waited for first: `init` reads nothing at a put, so the
        // value it holds before the load is the saved one already
        await putValue(rt, VALUE_A);
        const reloadsI = await reloadsAt(rt);
        const loadedI = await loadProject(rt, SLOT_SECOND, { events: log, from: SLOT_SECOND, saved: [SLOT_FIRST, SLOT_SECOND] });
        expect(loadedI!.args[0], 'I: slot 2 was loaded again').toBe(SLOT_SECOND);
        await pollUntil(rt.clock, () => reloadsAt(rt), (n) => n > reloadsI, { withinMs: WITHIN_MS, message: 'I: the fixture is reloaded' });
        await expectSeen(rt, VALUE_B, 'I: the saved value is back');

        await rt.session.expectNoFault('after case I');
        // E: copy slot 1 to slot 3: a file with the same sections; clear slot 3: its file moves to the archive
        await copyPasteProject(rt, SLOT_FIRST, SLOT_COPY);
        const copyPath = (
          await pollUntil(rt.clock, () => dkpPaths(rt), (p) => slotFile(p, SLOT_COPY) !== undefined, {
            withinMs: WITHIN_MS,
            message: 'E: the pasted file of slot 3 appears',
          })
        ).find((p) => slotFile([p], SLOT_COPY))!;
        const source = dkpOf(await run.usb(rt, (dk) => readStoreFile(dk, first!)));
        const copy = dkpOf(await run.usb(rt, (dk) => readStoreFile(dk, copyPath)));
        expect(nameOfFile(copyPath), 'E: the copy keeps the name').toBe(name);
        expect({ slot: copy.slot, counter: copy.counter, stamp: copy.stamp }, 'E: the copy has its own slot and counter, the stamp of the source').toEqual({
          slot: SLOT_COPY,
          counter: 1,
          stamp: source.stamp,
        });
        expect(copy.sections.equals(source.sections), 'E: the copy has the sections of the source').toBe(true);
        await rt.session.expectNoFault('after the paste');
        const sinceClear = await log.mark();
        await clearProject(rt, SLOT_COPY);
        await snap('e-cleared');
        const archived = `${ARCHIVE}${name}-${hex8(copy.stamp)}.dkp`;
        const afterClear = await pollUntil(rt.clock, () => projectPaths(usb), (p) => p.includes(archived), {
          withinMs: WITHIN_MS,
          message: () => `E: ${archived} appears (events ${log.summary(sinceClear)})`,
        });
        expect(slotFile(afterClear, SLOT_COPY), 'E: slot 3 has no file after the clear').toBeUndefined();

        await rt.session.expectNoFault('after case E');
        // G: the exports a browsing module calls (dk_project_list, dk_project_get) show the saved projects: the fixture's queries list slot 1 with its name and its file, and its summary names the fixture
        const ask = <T>(call: (service: ProjectUserClient) => Promise<T>): Promise<T> =>
          run.usb(rt, async (dk) => {
            const mod = (await dk.modules()).find((m) => m.name === USER);
            const channel = createDeviceModuleChannel({
              settings: deviceSettingsChannel(USER),
              queries: deviceQueryChannel(async () => dk.moduleQueries(mod!.index, mod!.uiInstance!, () => true)),
              files: noFiles,
            });
            return call(createModuleClient(channel).service(ProjectUser));
          });
        const listed = await pollUntil(
          rt.clock,
          async () => {
            const r = await ask((q) => q.list({ firstSlot: 0 }));
            return r.ok ? r.value : null;
          },
          (l) => l !== null && l.items.find((i) => i.slot === SLOT_FIRST)?.dataUnknown === false,
          { withinMs: WITHIN_MS, message: 'G: the list knows the files' },
        );
        const entry = listed!.items.find((i) => i.slot === SLOT_FIRST);
        expect(entry, 'G: slot 1 is in the list').toBeDefined();
        expect(entry!.hasData, 'G: slot 1 has data').toBe(true);
        expect(entry!.name, 'G: the listed name is the project name').toBe(name.slice(0, 16));
        const got = await pollUntil(
          rt.clock,
          async () => {
            const r = await ask((q) => q.get({ slot: SLOT_FIRST }));
            return r.ok ? r.value : null;
          },
          (v) => v !== null && !v.loading,
          { withinMs: WITHIN_MS, message: 'G: the summary of slot 1 is read' },
        );
        expect(got!.found, 'G: the summary of slot 1 is found').toBe(true);
        expect(
          got!.modules.map((m) => m.id),
          'G: the module list of slot 1 holds the fixture',
        ).toContain(USER);
        // the settings of the fixture in slot 1: the value it saved under "seen" (VALUE_A, a 32-bit word), read from the file of the slot
        const saved = await pollUntil(
          rt.clock,
          async () => {
            const r = await ask((q) => q.getSettings({ slot: SLOT_FIRST, module: USER, version: got!.counter, cursor: 0 }));
            return r.ok ? r.value : null;
          },
          (v) => v !== null && !v.loading,
          { withinMs: WITHIN_MS, message: 'G: the settings of the fixture in slot 1 are read' },
        );
        expect(saved!.found, 'G: slot 1 holds settings of the fixture').toBe(true);
        const seen = saved!.entries.find((e) => e.key === 'seen');
        expect(seen, `G: the fixture's saved "seen" is listed (keys ${saved!.entries.map((e) => e.key).join()})`).toBeDefined();
        expect([...seen!.value], 'G: its value is the one saved in case A').toEqual([...word32(VALUE_A)]);
        expect(seen!.valueLength, 'G: its full length').toBe(4);
        // the raw file of slot 1: a .dkp that starts with its magic, and as long as the total the first page names
        const raw = await pollUntil(
          rt.clock,
          async () => {
            const r = await ask((q) => q.readFile({ slot: SLOT_FIRST, version: got!.counter, offset: 0 }));
            return r.ok ? r.value : null;
          },
          (v) => v !== null && !v.loading,
          { withinMs: WITHIN_MS, message: 'G: the file of slot 1 is read' },
        );
        expect(raw!.found, 'G: slot 1 has a file').toBe(true);
        expect(new TextDecoder().decode(raw!.data.slice(0, 4)), 'G: the file starts with its magic').toBe('DKPJ');
        expect(raw!.data.length, 'G: the first page holds the file up to one page').toBe(Math.min(raw!.total, 768));

        // H: a module list longer than one page. Only the device shows that `dk_project_modules` pages a file's list past the summary's first 8 on the real service: slot 1's file
        // (not the current project) is replaced by one that lists 12 modules, as a card swap or an upload would, and the fixture's queries read it back across pages.
        const LISTED = 12;
        const listPath = slotFile(await projectPaths(usbOf(rt)), SLOT_FIRST)!;
        await run.usb(rt, async (dk) => {
          const raw = await readStoreFile(dk, listPath);
          const old = dkpOf(raw);
          const body = Buffer.concat(
            Array.from({ length: LISTED }, (_, i) => {
              const id = Buffer.from(`t/m${String(i).padStart(2, '0')}`);
              return Buffer.concat([Buffer.of(id.length), id, word32(i + 1)]);
            }),
          );
          const section = Buffer.concat([Buffer.of(1, body.length >> 8, body.length & 0xff), body]);
          const file = Buffer.concat([raw.subarray(0, 42), section]);
          file.writeUInt32BE(file.length, 34);
          file.writeUInt32BE(old.counter + 1, 30);
          file.writeUInt32BE(0, 38);
          file.writeUInt32BE(crc32(file.subarray(42), crc32(file.subarray(0, 38))), 38);
          await dk.delete(listPath);
          await dk.put(listPath, file);
        });
        const summary = await pollUntil(
          rt.clock,
          async () => {
            const r = await ask((q) => q.get({ slot: SLOT_FIRST }));
            return r.ok ? r.value : null;
          },
          (v) => v !== null && !v.loading && v.moduleTotal === LISTED,
          { withinMs: WITHIN_MS, message: 'H: the summary of slot 1 counts the 12 listed modules' },
        );
        expect(summary!.modules.length, 'H: the summary holds the first page of 8').toBe(8);
        const seenIds: string[] = summary!.modules.map((m) => m.id);
        while (seenIds.length < LISTED) {
          const page = await pollUntil(
            rt.clock,
            async () => {
              const r = await ask((q) => q.getModules({ slot: SLOT_FIRST, start: seenIds.length }));
              return r.ok ? r.value : null;
            },
            (v) => v !== null && !v.loading,
            { withinMs: WITHIN_MS, message: `H: the modules from ${seenIds.length} are read` },
          );
          expect(page!.found, 'H: slot 1 has a file').toBe(true);
          expect(page!.modules.length, `H: a page from ${seenIds.length} is not empty`).toBeGreaterThan(0);
          seenIds.push(...page!.modules.map((m) => m.id));
        }
        expect(seenIds, 'H: the pages after the first 8 give every listed module in order').toEqual(
          Array.from({ length: LISTED }, (_, i) => `t/m${String(i).padStart(2, '0')}`),
        );

        await rt.session.expectNoFault('the project service flows');
      },
      1_800_000,
    );

    // that an unload reaches the open project's list, and that the stock save and load carry the shorter list, only the firmware shows; the rules are host tests (tests/service/removals.rs)
    test('a module the user unloads stays out of the saved project', async () => {
      const rt = await run.load('project-removal', spec());
      const usb = usbOf(rt);
      const log = await ProjectLog.openBoot(usb, rt.clock, [USER]);
      await log.until('STABLE', () => true, { what: 'STABLE at the start' });
      const loaded = async () => (await usb((dk) => dk.modules())).map((m) => m.name);
      const unload = (id: string) => unloadLive(rt, usb, run.plan, run.mod(id).name);

      // project A lists both modules; SINE is unloaded and A saved again
      await saveProjectAs(rt, SLOT_FIRST, { events: log });
      await unload(SINE);
      await savePanelProject(rt, { events: log, from: SLOT_FIRST });
      expect(await loaded(), 'the unloaded module did not come back').not.toContain(SINE);
      const path = slotFile(await projectPaths(usb), SLOT_FIRST)!;
      const file = dkpOf(await usb((dk) => readStoreFile(dk, path)));
      expect(file.sections.includes(Buffer.from(SINE)), 'the saved list does not name it').toBe(false);
      expect(file.sections.includes(Buffer.from(USER)), 'the saved list names the other').toBe(true);

      // project B, then A again with the other module unloaded too: only that one is loaded
      await saveProjectAs(rt, SLOT_SECOND, { events: log, from: SLOT_FIRST });
      await unload(USER);
      const since = await log.mark();
      await loadProject(rt, SLOT_FIRST, { events: log, from: SLOT_SECOND, saved: [SLOT_FIRST, SLOT_SECOND], dirty: 'discard' });
      await log.until('PROJECT_MODULE', (e) => e.args[1] === 2 && e.args[4]! >>> 0 === idHash(USER), { since, what: 'the module of A is loaded again' });
      expect(await loaded()).toContain(USER);
      expect(await loaded()).not.toContain(SINE);
    }, 1_800_000);

    // No device case for the first bind at a start: the emulator's restart does not keep the firmware's persisted project record (the slot byte reads -1 after it, no
    // project is current), so the precondition cannot be made here. The first bind is covered by the service's unit tests; what the slot byte holds at a real boot stays [D].
  },
);
