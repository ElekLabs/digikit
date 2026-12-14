// The shape of one command's rule. The planner holds a table of them, one per command kind, grouped by behaviour in the files beside this one.
import type { Command, CommandKind } from '../command';
import type { Answers, Outcome } from '../plan';
import type { DocumentFacts, SessionFacts } from '../session-state';

/** What a rule reads: the facts, its command, the answers so far. `doc` is the open workspace's (rules run only while one is open). */
export interface Ctx<K extends CommandKind> {
  facts: SessionFacts;
  doc: DocumentFacts;
  command: Extract<Command, { kind: K }>;
  answers: Answers;
}

/**
 * The admission class of a command: what it needs (`planner/admission.ts` has each class's claims on the resources of `resources.ts`) and what it
 * does when something holds that. `user`: the card, the library and the emulator, refused while they are held. `emulator`: the emulator and its card.
 * `save`: the card, the library and the selection, and it runs beside a boot. `edit`: reads the document alone, so only a leave that has not
 * committed holds it back. `leave`: replaces the workspace, so it takes everything: it stops a boot and waits for the rest. `release`: lets go of the
 * card (Stop Emulator), admitted as a leave is. `interrupt`: like `leave`, and takes the slot behind a run that cannot stop. `quit`: like `interrupt`,
 * and no other owner's job holds it. `autosave`: dropped whenever a run or another owner's job is in flight. `checkpoint` and `event`: kept as the latest until what
 * they need is free. `target`: selects the app's target and writes the document's target field; it runs after the runs that hold the selection, in
 * the order of arrival. `device`: a device's own event, kept as the latest behind the device connection, a pick and a leave.
 */
export type Admission =
  | 'user'
  | 'leave'
  | 'release'
  | 'save'
  | 'emulator'
  | 'edit'
  | 'interrupt'
  | 'quit'
  | 'autosave'
  | 'checkpoint'
  | 'event'
  | 'target'
  | 'device';

/** What a rule answers before the queue's admission is added. */
export type Body = Outcome;

export interface Rule<K extends CommandKind> {
  /** The class of the command. */
  admission: Admission;
  /** Whether the command applies to this workspace at all (else `hidden`). Decided before the queue and before any question. */
  applies(ctx: Ctx<K>): boolean;
  plan(ctx: Ctx<K>): Body;
}

export type Rules = { [K in CommandKind]: Rule<K> };
export type RulesOf<K extends CommandKind> = { [P in K]: Rule<P> };
