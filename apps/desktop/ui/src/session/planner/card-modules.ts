// Update Card Modules: the modules of the card that the runtime refused as built for another runtime or ABI are rebuilt from the library and installed, with one
// restart (docs/design/workspace-session.md, "Card lifecycle"). What was refused is a fact of the emulator target, set from the runtime's own load codes after a boot.
import { makePlan, wait } from '../plan';
import type { RulesOf } from './rule';
import { shown } from './targets';

export const cardModulesRules = {
  updateCardModules: {
    // the emulator's own command: a boot, a reload or another emulator job keeps it waiting (a library job does not)
    admission: 'emulator',
    applies: shown,
    plan({ facts }) {
      const { booting, staleModules } = facts.targets.emulator;
      if (booting || facts.card !== 'mounted') return wait('The card is starting.');
      if (staleModules.update.length === 0) return wait('No card module was refused as built for an older runtime.');
      return makePlan('Updating card modules', [
        { kind: 'installModules', ids: staleModules.update, text: 'Updating card modules…' },
      ]);
    },
  },
} satisfies RulesOf<'updateCardModules'>;
