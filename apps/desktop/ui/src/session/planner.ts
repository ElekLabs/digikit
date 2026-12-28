// The planner: what a command does in the state the session is in, as data. `plan` is pure: it reads plain facts and answers a Plan (typed steps,
// nothing performed), an Inquiry (an answer is missing) or a Refusal. It decides; it never performs. `explain` is the same function asked with no
// answers, so a menu, a shortcut or a button can never be enabled where the command would be refused.
//
// The rules are one table, a rule per command, grouped by behaviour in planner/: leaving, creating, saving, editing, the emulator, the card and the
// target. The queue's admission (refuse, wait, drop, interrupt a boot) is decided in planner/admission.ts for every rule alike.
import type { Command } from './command';
import { hidden, type Admit, type Answers, type Outcome, type Refusal } from './plan';
import type { SessionFacts } from './session-state';
import { admit, beforeFirst, claimsOf } from './planner/admission';
import { cardRules } from './planner/card';
import { cardModulesRules } from './planner/card-modules';
import { createRules } from './planner/create';
import { editRules } from './planner/edit';
import { emulatorRules } from './planner/emulator';
import { leaveRules } from './planner/leave';
import type { Ctx, Rule, Rules } from './planner/rule';
import { saveRules } from './planner/save';
import { NOTHING_OPEN, OPENS_FIRST, STARTING, starting } from './planner/startup';
import { targetRules } from './planner/target';

const rules: Omit<Rules, 'startup'> = {
  ...leaveRules,
  ...createRules,
  ...saveRules,
  ...editRules,
  ...emulatorRules,
  ...cardRules,
  ...cardModulesRules,
  ...targetRules,
};

/** The facts as the queue's admission reads them before the first workspace: the state is as when open (Startup, Open, New and Quit are admitted). */
const asOpen = (facts: SessionFacts): SessionFacts =>
  facts.state.kind === 'starting' ? { ...facts, state: { ...facts.state, kind: 'open' } } : facts;

/** How a command is taken, and what it plans once its answers are in: the one entry of `plan` and `admission`. */
interface Entry {
  how: Admit;
  body(answers: Answers): Outcome;
}

function enter(facts: SessionFacts, command: Command): Entry | Refusal {
  const first = facts.state.kind === 'starting';
  const own = first ? STARTING[command.kind] : undefined;
  if (own) {
    // a Quit has nothing to keep before the first workspace, and waits for nothing: it goes beside whatever the start runs, hung or not
    const how = command.kind === 'quit' ? 'beside' : admit(asOpen(facts), command.kind, own);
    return typeof how === 'object' ? how : { how, body: (answers) => starting(facts, command, answers)! };
  }
  // the app always has a workspace open: only Startup, before it, makes one
  if (command.kind === 'startup') return hidden();
  // before the first workspace nothing is open: the rules read that
  const doc = facts.document ?? (first ? NOTHING_OPEN : undefined);
  if (!doc) return hidden();
  // the rule of this kind, read with its own command type
  const rule = rules[command.kind] as Rule<typeof command.kind>;
  const ctx = (answers: Answers) => ({ facts, doc, command, answers }) as Ctx<typeof command.kind>;
  // not applicable beats busy: a Start with a card running is hidden, whatever else runs
  if (!rule.applies(ctx({}))) return hidden();
  const { admission } = rule;
  if (first && !OPENS_FIRST.has(command.kind)) return beforeFirst(admission);
  const how = admit(asOpen(facts), command.kind, admission);
  return typeof how === 'object' ? how : { how, body: (answers) => rule.plan(ctx(answers)) };
}

/** What a run of the command holds until its boot step starts: the claims of its admission class. */
export const claimsOfCommand = (kind: Command['kind']) =>
  claimsOf(STARTING[kind] ?? rules[kind as keyof typeof rules].admission);

/** How the queue takes the command now: run it, interrupt a boot, queue it behind the run, keep it as the latest, or why not. */
export function admission(facts: SessionFacts, command: Command): Admit | Refusal {
  const entry = enter(facts, command);
  return 'how' in entry ? entry.how : entry;
}

export function plan(facts: SessionFacts, command: Command, answers: Answers): Outcome {
  const entry = enter(facts, command);
  if (!('how' in entry)) return entry;
  const outcome = entry.body(answers);
  return outcome.kind === 'plan' ? { ...outcome, admit: entry.how } : outcome;
}

/** What a menu, a shortcut or a button shows of a command now. */
export interface Explained {
  visible: boolean;
  enabled: boolean;
  /** Why it is not enabled, in short plain English. */
  reason?: string;
  /** The hold that keeps it waiting, by its label: the menus say it once. */
  holder?: string;
}

export function explain(facts: SessionFacts, command: Command): Explained {
  const outcome = plan(facts, command, {});
  if (outcome.kind !== 'refused') {
    return { visible: true, enabled: true };
  }
  if (outcome.why === 'hidden') return { visible: false, enabled: false };
  return {
    visible: true,
    enabled: false,
    ...('reason' in outcome && { reason: outcome.reason }),
    ...('holder' in outcome && outcome.holder && { holder: outcome.holder }),
  };
}
