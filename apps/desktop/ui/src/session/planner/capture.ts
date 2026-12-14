// What a write asks of the card, from the facts: the overlay when the card is mounted and idle, and the running state with it while the
// emulator can give one. A card that boots or reloads is released and remounted, so it is not read at all: the write keeps the document's
// last good overlay and checkpoint. The target says whether it boots (its own fact, not the run's): a Save beside a boot, the autosave and a
// command that interrupts one all see it.
import type { WorkspaceCapture } from '@digi/workbench-core/host/workspace.ts';
import { captureOf, saveScope } from '../../workspace/workspace-decisions';
import type { Step } from '../plan';
import { EMULATOR, takes } from '../resources';
import type { SessionFacts } from '../session-state';

const emulatorHeld = (facts: SessionFacts) => facts.holds.some((hold) => takes(hold.claims, EMULATOR));

/** The emulator's running state can be captured: it runs, and no boot, reload or switch is under way. */
export const capturable = (facts: SessionFacts): boolean =>
  facts.emulatorLoaded && !emulatorHeld(facts) && !facts.targets.emulator.booting;

/** The workspace's card is mounted and idle: a reload releases and remounts it, and a read then fails. */
export const cardReadable = (facts: SessionFacts): boolean =>
  facts.card === 'mounted' && !facts.targets.emulator.booting && !emulatorHeld(facts);

/** What a write may ask of the card now: `snapshot` is the most (a background write asks for the overlay at most). */
export const captureNow = (facts: SessionFacts, most: 'snapshot' | 'overlay' = 'snapshot'): WorkspaceCapture =>
  captureOf(saveScope({ mounted: cardReadable(facts), emulatorRunning: most === 'snapshot' && capturable(facts) }));

/** The Log line of a user write that kept the card as it was, because the card is mounted but boots. */
export const bootedNote = (facts: SessionFacts): Step[] =>
  facts.card === 'mounted' && !cardReadable(facts)
    ? [{ kind: 'note', text: 'Saved. The card is saved as it was before this boot.', announce: true }]
    : [];
