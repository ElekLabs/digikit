// The card of the open workspace: Replace (a card image or a folder of WAV files, one operation whatever the source), Export Card and Show Card. All
// need the emulator section and are offered with the emulator as the target, as the Card submenu is.
import { ask, cancelled, makePlan, type Step } from '../plan';
import { startSteps } from './boot';
import { persistStep } from './persist-step';
import { shown } from './targets';
import type { RulesOf } from './rule';

export const REPLACE_CARD =
  "Replace this workspace's card? The current card and its checkpoint are dropped. Save first to keep them.";

export const cardRules = {
  // confirm, pick, build the new base, one edit; a running card restarts on it. Cancel, and a failed build, change nothing.
  replaceCard: {
    admission: 'user',
    applies: shown,
    plan({ command, facts, doc, answers }) {
      if (answers.confirm === undefined) return ask({ ask: 'confirm', message: REPLACE_CARD, action: 'Replace' });
      if (!answers.confirm) return cancelled();
      if (answers.input === undefined) return ask({ ask: 'input', source: command.source });
      if (answers.input === null) return cancelled();
      const pin = doc.doc.emulator?.firmware;
      if (!pin) return cancelled();
      const steps: Step[] = [
        {
          kind: 'buildCard',
          build: {
            mode: 'replace',
            source: command.source,
            input: answers.input,
            pin: { path: pin.path, runtime: pin.runtime, dsp: pin.dsp },
          },
          text: 'Building card…',
        },
        { kind: 'edit', edit: { edit: 'newCard' } },
        ...(facts.card === 'mounted' ? [{ kind: 'stop' } satisfies Step, ...startSteps(pin.path)] : []),
        { kind: 'note', text: 'Card replaced. Save to keep it.', announce: true },
      ];
      return makePlan('Replacing card', steps);
    },
  },
  // the card as one .img file; a running card's overlay is read into the recovery copy first (the folder is not written)
  exportCard: {
    admission: 'user',
    applies: shown,
    plan({ facts, doc, answers }) {
      if (answers.destination === undefined) {
        return ask({ ask: 'destination', purpose: 'export', name: `${doc.doc.name}.img` });
      }
      if (answers.destination === null) return cancelled();
      const reads = facts.card === 'mounted';
      const reading: Step[] = reads
        ? [
            persistStep(
              { target: 'working', capture: 'overlay', quiet: true, background: false },
              { text: 'Reading card…' },
            ),
          ]
        : [];
      return makePlan('Exporting card image', [
        ...reading,
        { kind: 'exportCard', destination: answers.destination, persisted: reads, text: 'Writing card image…' },
        { kind: 'note', text: 'Card image saved.', announce: true },
      ]);
    },
  },
  revealCard: {
    admission: 'user',
    applies: shown,
    plan: () => makePlan('Showing card', [{ kind: 'reveal', what: 'card' }]),
  },
} satisfies RulesOf<'replaceCard' | 'exportCard' | 'revealCard'>;
