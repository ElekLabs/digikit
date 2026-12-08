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
 * How the queue treats the command: `user` (refused while another runs or any hold holds: it uses the document and the emulator), `emulator` (like `user`, but only a hold of
 * the emulator refuses it: a Reload, Cold Boot or Rebuild acts on the emulator alone; a hold's scope is `Hold.blocks`), `edit` (a pure edit: runs beside a run, but not one that has yet to commit its leave),
 * `leave` (replaces the workspace: like `user` but a hold of the emulator does not refuse it, it pre-empts a boot and stops an emulator job), `save` (writes the document: like `leave`, and it runs beside a boot),
 * `interrupt` (may stop a boot), `quit` (like `interrupt`, and no job holds it back), `autosave` (dropped when anything runs), `event` (a
 * device or file event: kept as the latest).
 */
export type Admission = 'user' | 'leave' | 'save' | 'emulator' | 'edit' | 'interrupt' | 'quit' | 'autosave' | 'event';

/** What a rule answers before the queue's admission is added. */
export type Body = Outcome;

export interface Rule<K extends CommandKind> {
  admission: Admission;
  /** Whether the command applies to this workspace at all (else `hidden`). Decided before the queue and before any question. */
  applies(ctx: Ctx<K>): boolean;
  plan(ctx: Ctx<K>): Body;
}

export type Rules = { [K in CommandKind]: Rule<K> };
export type RulesOf<K extends CommandKind> = { [P in K]: Rule<P> };
