import { type RuntimeEvent } from '@digi/dk-session';
import { viewClassOf, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { REDRAW, SETTLE, pickSine, type Rt } from './panel-waits.ts';
import { topChanged } from './ui.ts';
import { panelTurn } from './panel-ops.ts';
import { ProjectLog, forSlot } from './project-log.ts';
import { closeToMain, moveCursor } from './menu-cursor.ts';
import { projectsListed } from './project-slots.ts';

/**
 * Options of the project flows. `events`: with the project service loaded, the flow waits on its event (PROJECT_SAVED, PROJECT_LOADED) instead of a fixed time. `from`: the slot of the
 * current project (default 0): SAVE PROJECT AS and LOAD PROJECT open with the cursor on it (on the first slot when there is none); MANAGE PROJECTS always opens on the first slot. Slots are the
 * firmware's numbers (0 to 127, the events' slot): the list shows slot 0 as 001.
 */
export interface ProjectFlow {
  events?: ProjectLog;
  from?: number;
}

/**
 * The main screen with nothing above it: the help bubble is the top view then (`closeToMain`; MainScreenView is the bottom view). A popup, such as the one a pattern change
 * shows, lies above it until it closes by itself, and a dialog until it is done.
 */
const mainScreenOnTop = (rt: Rt, what: string): Promise<void> =>
  rt.ui.wait({
    state: async () => (await rt.ui.stack())[0]?.vptr,
    done: (top?: number) => top === viewClassOf(rt.session.options.device, 'help_bubble'),
    withinMs: 10_000,
    what,
  });

/** The end of a rename, paste or clear: no event exists and the dialog's view is not known to leave the stack, so the firmware gets emulated time (measured at about 2 s). */
const DIALOG_MS = 2000;

/** SETTINGS, then its PROJECT row: the lists do not wrap and keep their cursor between visits, so the cursor goes to the first row. */
async function openProjectMenu(rt: Rt): Promise<void> {
  await rt.ui.tap('SETTINGS', { until: { view: 'settings' } });
  await moveCursor(rt, 0);
  await rt.ui.tap('YES', { until: { view: 'project_menu' } });
}

/**
 * SETTINGS, PROJECT, then item `item` of it (0 LOAD PROJECT, 1 SAVE PROJECT AS, 2 MANAGE PROJECTS) opened. The PROJECT menu keeps its cursor between visits and does not wrap, so the
 * cursor is moved to the row from wherever it stands. Returns the view of the item list (the observer's snapshot, once the list is on top).
 */
async function openProjectItem(rt: Rt, item: number): Promise<void> {
  await openProjectMenu(rt);
  await moveCursor(rt, item);
  await rt.ui.tap('YES', { until: { view: 'project_list' } });
}

/** Move the list cursor to row `row` of the list on top (SAVE PROJECT AS and MANAGE PROJECTS list the 128 slots, so the row is the slot; LOAD PROJECT lists the saved ones). */
const slotCursor = (rt: Rt, row: number): Promise<void> => moveCursor(rt, row);

/** Leave a project list for the main screen: NO until the top view is the main screen (a list, PROJECT, SETTINGS; a message still shown after a paste is one more). */
const leaveMenus = (rt: Rt): Promise<void> => closeToMain(rt);

/**
 * In MANAGE PROJECTS (which always opens on the first slot, whatever the current project): open the command panel of `slot` (RIGHT) and take command `index` (0 CLEAR, 1 DELETE,
 * 2 RENAME, 3 LOAD FROM, 4 SAVE TO, 5 TOGGLE lock, 6 PURGE ALL). The panel stays open after a command; `closeManage` closes it (LEFT) and leaves the menus.
 */
async function manage(rt: Rt, slot: number, index: number): Promise<void> {
  await openProjectItem(rt, 2);
  await slotCursor(rt, slot);
  await rt.ui.tap('RIGHT', { until: { ms: 500, why: REDRAW } });
  for (let i = 0; i < index; i++) await rt.ui.tap('DOWN', { until: { ms: 200, why: REDRAW } });
  await rt.ui.tap('YES', { until: { ms: 500, why: REDRAW } });
}

async function closeManage(rt: Rt): Promise<void> {
  await rt.ui.tap('LEFT', { until: { ms: 300, why: REDRAW } });
  await leaveMenus(rt);
}

/**
 * Save the current project through FUNC+SETTINGS. A project that has no slot yet gets the slot list (cursor on 001), YES opens the name editor and YES saves; a project with a slot
 * gets "SAVE ALL PATTERNS AND PROJ SETTINGS? Y/N", YES saves and the second YES lands on the main screen, where it does nothing. `from` is the slot the save goes to (default 0).
 * With `events` the end is PROJECT_SAVED of that slot (the event is returned); without, a fixed wait.
 */
export async function savePanelProject(
  rt: Rt,
  { events, from = 0 }: ProjectFlow = {},
): Promise<RuntimeEvent | undefined> {
  return withSaveStall(rt.session, () => saveProject(rt, { events, from }));
}

/** Runs `save` with the main-loop stall limit raised for the stock save (it copies the 14.5 MB project on the main loop: about 3.2 s of emulated time without a heartbeat, measured, memcpy), and restores it, also when the save fails. */
export async function withSaveStall<T>(
  session: Pick<Rt['session'], 'options' | 'client'>,
  save: () => Promise<T>,
): Promise<T> {
  const stall = session.options.stallMs ?? 1000;
  if (stall === 0 || stall >= SAVE_STALL_MS) return save();
  await session.client.watchdogConfig(SAVE_STALL_MS);
  try {
    return await save();
  } finally {
    await session.client.watchdogConfig(stall);
  }
}

/** The emulated main-loop stall the stock project save may show (3.2 s measured, with margin). */
const SAVE_STALL_MS = 4000;

/** The key whose result is a project event: it ends when the service has logged `kind` of `slot` since `since`; the event is returned. */
async function tapForEvent(
  rt: Rt,
  key: string,
  events: ProjectLog,
  kind: 'PROJECT_SAVED' | 'PROJECT_LOADED',
  slot: number,
  since: number,
): Promise<RuntimeEvent> {
  let found: RuntimeEvent | undefined;
  await rt.ui.tap(key, {
    until: {
      state: async () => {
        await events.pump();
        return (found = events.all(kind, forSlot(slot), since)[0]);
      },
      done: (e?: RuntimeEvent) => e !== undefined,
      withinMs: 30_000,
      what: `${kind} slot ${slot}`,
    },
  });
  return found!;
}

/**
 * What a load does with the unsaved changes of the open project. Loading another project asks "SAVE '<name>' BEFORE LOADING?": `save` answers YES (stock saves, then
 * loads); `discard` answers NO, and YES to "ANY CHANGES WILL BE LOST. PROCEED WITH LOADING?". Loading the open project asks only the second question: `reload`.
 */
export type DirtyAnswer = 'save' | 'discard' | 'reload';

/** YES on the project to load, then the answers to what a project with unsaved changes is asked (`DirtyAnswer`). Ends on PROJECT_LOADED; without `events` (no project service), when the PROJECT menu is on top again. */
async function chooseAndAnswer(
  rt: Rt,
  events: ProjectLog | undefined,
  slot: number,
  since: number,
  dirty: DirtyAnswer,
): Promise<RuntimeEvent | undefined> {
  const menu = viewClassOf(rt.session.options.device, 'project_menu');
  const confirm = viewClassOf(rt.session.options.device, 'confirm');
  const screen = async () => (await rt.session.client.framebufferGet({ hash: true, data: true })).data_b64!;
  let found: RuntimeEvent | 'asked' | 'closed' | undefined;
  let answered = '';
  for (const key of dirty === 'discard' ? ['YES', 'NO', 'YES'] : ['YES', 'YES']) {
    await rt.ui.tap(key, {
      until: {
        state: async () => {
          await events?.pump();
          found = events?.all('PROJECT_LOADED', forSlot(slot), since)[0];
          const top = (await rt.ui.stack())[0]?.vptr;
          // a question is another one when its text is
          if (!found && top === confirm && (await screen()) !== answered) found = 'asked';
          if (!found && !events && top === menu) found = 'closed';
          return found;
        },
        done: (e?: RuntimeEvent | 'asked' | 'closed') => e !== undefined,
        withinMs: 30_000,
        what: `PROJECT_LOADED slot ${slot} or a question about unsaved changes`,
      },
    });
    if (found === 'closed') return undefined;
    if (found !== 'asked') return found;
    await rt.ui.wait({ ms: DIALOG_MS, why: SETTLE });
    answered = await screen();
  }
  throw new Error(`loadProject: a third question before the load of slot ${slot}`);
}

/** The current project's slot (-1: none), the signed byte of the firmware (`current_slot_byte` of the device file). */
async function currentSlot(rt: Rt): Promise<number> {
  const device = rt.session.options.device;
  const at = viewStackFacts(device)?.currentSlotByte;
  if (at === undefined) throw new Error(`${device} has no current_slot_byte in [ui] of its device file`);
  return new Int8Array(await emulatorRead(rt.session)(at, 1))[0]!;
}

async function saveProject(rt: Rt, { events, from = 0 }: ProjectFlow): Promise<RuntimeEvent | undefined> {
  const since = await events?.mark();
  await mainScreenOnTop(rt, 'the main screen is on top before the save dialog opens');
  // The current project's slot decides the dialog: a project with a slot gets the confirmation (YES saves into its slot), a project without one gets the slot list (YES opens the
  // name editor, YES saves). The firmware's slot byte says which, so the key waits for that view and no other.
  const confirm = (await currentSlot(rt)) >= 0;
  await rt.ui.tap('SETTINGS', {
    held: 'FUNC',
    until: { view: confirm ? 'confirm' : 'project_list' },
  });
  if (!confirm) await rt.ui.tap('YES', { until: { view: 'name_editor' } });
  if (!events) {
    // No event without the project service; no state shows the end of the write: the card overlay of a repeated save may be byte-equal, and the firmware has no save-done word. Measure before shortening.
    await rt.ui.tap('YES', { until: { ms: 3500, why: SETTLE } });
    return undefined;
  }
  const saved = await tapForEvent(rt, 'YES', events, 'PROJECT_SAVED', from, since!);
  await mainScreenOnTop(rt, 'the save dialog closes');
  return saved;
}

/** Load slot 001 through SETTINGS; with `health` (default) check the session has no fault afterwards. With `events` the end is PROJECT_LOADED of slot 1. */
export async function loadPanelProject(
  rt: Rt,
  { health = true, events }: { health?: boolean } & ProjectFlow = {},
): Promise<RuntimeEvent | undefined> {
  const { session } = rt;
  const since = await events?.mark();
  await projectsListed(rt, [0]);
  await openProjectMenu(rt);
  await moveCursor(rt, 0); // LOAD PROJECT; then the list, the project and its confirmation
  await rt.ui.tap('YES', { until: { view: 'project_list' } });
  await rt.ui.tap('YES', { until: { stack: topChanged, what: 'the project is chosen' } });
  // No firmware word or runtime event marks the end of `loadProjectFromMmc` (only the popup text); callers read the loaded state afterwards. Measure before shortening.
  let loaded: RuntimeEvent | undefined;
  if (events) {
    loaded = await tapForEvent(rt, 'YES', events, 'PROJECT_LOADED', 1, since!);
  } else await rt.ui.tap('YES', { until: { ms: 6000, why: SETTLE } });
  // The load returns to the PROJECT menu over SETTINGS; the flow leaves the menus the way it found them, with NO, so the next SETTINGS opens the list alone.
  await rt.ui.wait({
    state: async () => (await rt.ui.stack())[0]?.vptr,
    done: (top?: number) => top === viewClassOf(rt.session.options.device, 'project_menu'),
    withinMs: 10_000,
    what: 'the load dialog closes (the PROJECT menu is on top again)',
  });
  await leaveMenus(rt);
  if (health) await session.expectNoFault('project loaded');
  return loaded;
}

// The flows below follow the stock menus as seen on screen (the same on both devices): SETTINGS > PROJECT holds LOAD PROJECT, SAVE PROJECT AS, MANAGE
// PROJECTS. SAVE PROJECT AS and MANAGE PROJECTS list all 128 slots; LOAD PROJECT lists the saved projects only, then CREATE NEW. A slot number is the firmware's (0 to 127),
// as in the log events; the list shows slot 0 as 001.

/**
 * SAVE PROJECT AS slot `slot`: the slot, YES (the name editor with the project's name), YES. With `events` the end is PROJECT_SAVED of the slot. The flow ends on the main screen
 * after the save returns to it.
 */
export async function saveProjectAs(
  rt: Rt,
  slot: number,
  { events, randomName = false }: ProjectFlow & { randomName?: boolean } = {},
): Promise<RuntimeEvent | undefined> {
  const since = await events?.mark();
  await openProjectItem(rt, 1);
  await slotCursor(rt, slot);
  await rt.ui.tap('YES', { until: { view: 'name_editor' } }); // the slot: opens the name editor
  if (randomName) {
    // a random name in the editor: the screen shows another name
    const screen = async () => (await rt.session.client.framebufferGet({ hash: true, data: true })).data_b64!;
    const shown = await screen();
    await rt.ui.tap('SETTINGS', {
      until: {
        state: screen,
        done: (now: string) => now !== shown,
        withinMs: 10_000,
        what: 'the name editor shows a new name',
      },
    });
  }
  let saved: RuntimeEvent | undefined;
  if (events) {
    saved = await tapForEvent(rt, 'YES', events, 'PROJECT_SAVED', slot, since!); // the name editor: save (the save returns to the PROJECT menu)
    await rt.ui.wait({ ms: DIALOG_MS, why: SETTLE }); // the dialog is closed inside the PROJECT menu: its depth is not shown to differ from the open menu
  } else await rt.ui.tap('YES', { until: { ms: 3500, why: SETTLE } });
  await leaveMenus(rt);
  return saved;
}

/**
 * LOAD PROJECT slot `slot`. The list holds the saved projects in slot order (`saved`), the cursor starts on the current one (`from`), and YES loads at once (no confirmation when
 * nothing is unsaved). With `events` the end is PROJECT_LOADED of the slot.
 * `dirty` answers the question without `events` too (a run without the project service). No test calls it so; one debug run proved it (finding 238 section 6.1).
 */
export async function loadProject(
  rt: Rt,
  slot: number,
  { events, from = 0, saved, dirty }: ProjectFlow & { saved: readonly number[]; dirty?: DirtyAnswer },
): Promise<RuntimeEvent | undefined> {
  const rows = [...saved].toSorted((a, b) => a - b);
  const at = rows.indexOf(from);
  const to = rows.indexOf(slot);
  if (at < 0 || to < 0)
    throw new Error(`loadProject: slots ${from} and ${slot} must be in the saved list ${rows.join(',')}`);
  const since = await events?.mark();
  await projectsListed(rt, saved);
  await openProjectItem(rt, 0);
  await slotCursor(rt, to);
  let loaded: RuntimeEvent | undefined;
  if (events || dirty) {
    loaded = dirty
      ? await chooseAndAnswer(rt, events, slot, since ?? 0, dirty)
      : await tapForEvent(rt, 'YES', events!, 'PROJECT_LOADED', slot, since!); // the project: loads
    await rt.ui.wait({ ms: DIALOG_MS, why: SETTLE }); // as in saveProjectAs: no view change shown
  } else {
    await rt.ui.tap('YES', { until: { ms: 6000, why: SETTLE } });
    if ((await rt.ui.stack())[0]?.vptr === viewClassOf(rt.session.options.device, 'confirm'))
      throw new Error(`loadProject: slot ${slot} asks about unsaved changes; say what to answer (\`dirty\`)`);
  }
  await leaveMenus(rt);
  return loaded;
}

/**
 * CREATE NEW, the last row of LOAD PROJECT: an empty project is the open one. Unsaved changes of the open project are discarded. `saved`: the slots that LOAD PROJECT lists.
 */
export async function createProject(rt: Rt, saved: readonly number[] = [0]): Promise<void> {
  await projectsListed(rt, saved);
  await openProjectItem(rt, 0);
  await slotCursor(rt, saved.length);
  await chooseAndAnswer(rt, undefined, -1, 0, 'discard');
  await rt.ui.wait({ ms: DIALOG_MS, why: SETTLE }); // as in saveProjectAs: no view change shown
  await leaveMenus(rt);
}

/**
 * RENAME of the project in slot `slot`: MANAGE PROJECTS, the slot, RIGHT, RENAME, the PROJECT NAME editor, SETTINGS for a random name, YES. The test reads the new name from the
 * firmware or the store after the next save (the store follows the save, not the rename).
 */
export async function renameProject(rt: Rt, slot: number): Promise<void> {
  await manage(rt, slot, 2);
  await rt.ui.tap('SETTINGS', { until: { ms: 300, why: REDRAW } }); // a random name
  await rt.ui.tap('YES', { until: { ms: DIALOG_MS, why: SETTLE } }); // the rename writes the slot header
  await closeManage(rt);
}

/**
 * COPY of slot `source` and PASTE to slot `to` in MANAGE PROJECTS: FUNC+RECORD on the source ("COPY PROJECT"), FUNC+STOP on the destination, YES to "Replace ... CONFIRM Y/N".
 */
export async function copyPasteProject(rt: Rt, source: number, to: number): Promise<void> {
  await openProjectItem(rt, 2);
  await slotCursor(rt, source);
  await rt.ui.tap('RECORD', { until: { view: 'popup' }, held: 'FUNC' }); // "COPY PROJECT": a popup that closes by itself
  await listOnTop(rt);
  await slotCursor(rt, to);
  await rt.ui.tap('STOP', {
    until: { stack: topChanged, what: 'the paste asks to replace' },
    held: 'FUNC',
  });
  await rt.ui.tap('YES', { until: { ms: DIALOG_MS, why: SETTLE } }); // Replace ... CONFIRM Y/N: the paste runs with a progress dialog that takes the keys
  await leaveMenus(rt);
}

/** The project list is the top view again (a popup over it has closed by itself): a cursor move reads the Menu of the top view. */
const listOnTop = (rt: Rt): Promise<void> =>
  rt.ui.wait({
    state: async () => (await rt.ui.stack())[0]?.vptr,
    done: (top?: number) => top === viewClassOf(rt.session.options.device, 'project_list'),
    withinMs: 10_000,
    what: 'the popup over the project list closes',
  });

/** CLEAR of slot `slot`: MANAGE PROJECTS, the slot, RIGHT, CLEAR, YES to "CLEAR '<name>'? Y/N". */
export async function clearProject(rt: Rt, slot: number): Promise<void> {
  await manage(rt, slot, 0);
  await rt.ui.tap('YES', { until: { ms: DIALOG_MS, why: SETTLE } }); // the confirmation: the clear writes the card with a progress dialog
  await closeManage(rt);
}

/** Choose each of the first `positions` entries of the machine list on the selected track and turn the encoders of its page. */
export async function sweepMachineList(rt: Rt, positions: number): Promise<void> {
  const { session } = rt;
  const key = session.options.device === 'dt2' ? 'SRC' : 'SYN';
  for (let k = 0; k < positions; k++) {
    await pickSine(rt, k, positions + 2);
    await rt.ui.tap(key, { until: { ms: 200, why: REDRAW } });
    for (const [enc, by] of [
      ['ENC A', 5],
      ['ENC B', -3],
      ['ENC C', 4],
    ] as const)
      await panelTurn(rt, enc, by, 80);
  }
}
