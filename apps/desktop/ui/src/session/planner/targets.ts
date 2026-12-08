// What the planner asks of the targets of the open workspace: the facts each target declares (`session/target`), read by name here so a rule never
// branches on the document's kind or the app's target itself.
import type { Ctx } from './rule';
import type { CommandKind } from '../command';

/** Where a rule looks: the facts and the document facts. */
export type Where<K extends CommandKind = 'start'> = Pick<Ctx<K>, 'facts' | 'doc'>;

/** The workspace has an emulator section: the one definition of it, for every rule. */
export const hasEmulator = ({ facts }: Where<CommandKind>) => facts.targets.emulator.declared;
/** The emulator is the app's selected target. */
export const onEmulator = ({ facts }: Where<CommandKind>) => facts.targets.emulator.selected;
/** The emulator's items of the menus: a section, and the emulator as the selected target. The one definition of it. */
export const shown = (where: Where<CommandKind>) => hasEmulator(where) && onEmulator(where);
/** The workspace's device is the app's selected target. */
export const onDevice = ({ facts }: Where<CommandKind>) =>
  facts.targets.device.declared && facts.targets.device.selected;
