// The one route of every command: the native menu, the title bar menus, the shortcuts and the buttons call `run`, and read `state` for
// what to show. A session command is asked of the planner (`explain`) and submitted; an owner's action (the layout, pause, the rename
// popover) is the owner's: it says its own state and does its own work. Nothing runs where the state says it is disabled: the reason is
// announced instead, so a late native event or a key behaves as the grey item would.
import type { Command } from '../session/command';
import type { Explained } from '../session/planner';
import { sessionCommandOf, type CommandId } from './command-table';

export interface CommandState {
  enabled: boolean;
  /** A toggle's state: set for the commands that are check items. */
  checked?: boolean;
  /** A session command's planner answer says it is not offered at all (Stop Emulator without a running emulator); unset for an owner's action. */
  visible?: boolean;
  /** Why it is not enabled, in short plain English. */
  reason?: string;
  /** The hold that keeps it waiting, by its label: the menus say it once. */
  holder?: string;
}

/** The owner of an action that is not a session command. */
export interface ActionOwner {
  state(): CommandState;
  run(): void;
}

export interface CommandRouter {
  /** Run the command if it is enabled; else say why. `arg` is the root of Open Recent. */
  run(id: CommandId, arg?: string): void;
  state(id: CommandId, arg?: string): CommandState;
}

export function createCommandRouter(options: {
  /** None where there is no workspace session (the browser): its commands are disabled. */
  session?: { submit(command: Command): Promise<unknown>; explain(command: Command): Explained };
  owners: Partial<Record<CommandId, ActionOwner>>;
  /** Why a refused command did nothing: a timed status message, not a failure. */
  say(text: string): void;
}): CommandRouter {
  const { session, owners, say } = options;
  const state = (id: CommandId, arg?: string): CommandState => {
    const command = sessionCommandOf(id, arg);
    if (command) {
      if (!session) return { enabled: false };
      const { visible, enabled, reason, holder } = session.explain(command);
      return { visible, enabled, ...(reason && { reason }), ...(holder && { holder }) };
    }
    return owners[id]?.state() ?? { enabled: false };
  };
  return {
    state,
    run(id, arg) {
      const now = state(id, arg);
      if (!now.enabled) {
        if (now.reason) say(now.reason);
        return;
      }
      const command = sessionCommandOf(id, arg);
      if (command) void session?.submit(command);
      else owners[id]?.run();
    },
  };
}
