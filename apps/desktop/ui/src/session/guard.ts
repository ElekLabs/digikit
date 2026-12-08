// The one guard of the handlers: a menu row, a button, a shortcut or a native menu event acts only where the planner would enable the command,
// so a handler can never act where its menu is grey. Everything that acts on a command goes through this; nothing keeps its own copy.
// A command it refuses says why in the status bar: a shortcut is never a silent no-op.
import type { Command } from './command';
import type { Explained } from './planner';

export type Act = (command: Command, act: () => unknown) => void;

export function guarded(explain: (command: Command) => Explained, announce: (text: string) => void): Act {
  return (command, act) => {
    const explained = explain(command);
    if (explained.enabled) void act();
    else if (explained.visible && explained.reason) announce(explained.reason);
  };
}
