// The app's target and the workspace: only Select Target writes the document's target. A device that connects is an event; it never
// changes a field the user owns (it may record what the device showed). A device that leaves is no command: the facts read the connection. The rules are the existing pure ones (`targetWrite`,
// `lastSeenWrite`, `withFirstTarget` in workspace-decisions.ts and workspace-edits.ts).
import { isEmpty, type WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { sameTarget } from '@digi/workbench-core/transfer/target.ts';
import { lastSeenWrite, targetKindOf, targetWrite } from '../../workspace/workspace-decisions';
import { ask, dropped, makePlan, type Step } from '../plan';
import type { Ctx, RulesOf } from './rule';
import { onDevice } from './targets';

/** Select the workspace's own target when it is opened: its device's port, or the emulator. Nothing for an empty workspace. */
export function ownTarget(doc: WorkspaceDocument): Step[] {
  if (doc.target === 'hardware' && doc.hardware) {
    return [{ kind: 'selectTarget', target: { kind: 'midi', port: doc.hardware.port } }];
  }
  return doc.target === 'emulator' ? [{ kind: 'selectTarget', target: { kind: 'emulator' } }] : [];
}

/**
 * The pick changes nothing: the target is selected already, except that an empty workspace takes a device it is picked again for as its first
 * target. Such a pick is no job and waits for nothing.
 */
const unchanged = ({ command, facts, doc }: Ctx<'selectTarget'>) =>
  sameTarget(command.target, facts.appTarget) && !(isEmpty(doc.doc) && command.target.kind === 'midi');

export const targetRules = {
  // a target pick holds the selection and nothing else: an emulator boot, a library job and a save of another owner are no concern of it, and a switch
  // never stops a boot. A pick that finds the selection held (another pick, a leave that has not committed, Stop Emulator) runs after it, and the
  // target already selected is read when it runs, not when it arrives.
  selectTarget: {
    admission: 'target',
    applies: () => true,
    plan(ctx) {
      const { command, doc, answers } = ctx;
      const { target } = command;
      const empty = isEmpty(doc.doc);
      // the device read selects its port, so once it has answered the target is selected and the plan goes on
      if (answers.device === undefined && unchanged(ctx)) {
        return makePlan('Selecting target', [], { job: false });
      }
      if (target.kind === 'midi' && answers.device === undefined) {
        return ask({
          ask: 'device',
          port: target.port,
          job: { label: 'Selecting target', text: `Identifying the device on ${target.port}…`, scope: 'target' },
        });
      }
      const steps: Step[] = [{ kind: 'selectTarget', target }];
      if (target.kind === 'midi') {
        const device = answers.device;
        if (!device) {
          // a port that does not answer: the app's target changes, the document does not
          steps.push({
            kind: 'note',
            text: `No device answered on ${target.port}. The workspace keeps its target.`,
            announce: false,
          });
        } else if (empty) {
          steps.push({ kind: 'edit', edit: { edit: 'firstTarget', device: device.model, port: target.port } });
        } else {
          const write = targetWrite(doc.doc, target, device.model);
          if (write?.kind === 'hardware') {
            steps.push({ kind: 'edit', edit: { edit: 'target', target: 'hardware', port: write.port } });
          }
        }
      } else if (targetWrite(doc.doc, target, undefined)) {
        steps.push({ kind: 'edit', edit: { edit: 'target', target: targetKindOf(target) } });
      }
      return makePlan('Selecting target', steps, { scope: 'target' });
    },
  },
  // a device's own event: it acts on the device target and the document's machine field, so an emulator boot does not hold it back
  deviceConnected: {
    admission: 'device',
    // a workspace on the model that connected, with the device selected
    applies: (where) => onDevice(where) && where.doc.doc.device === where.command.device,
    plan({ command, doc, answers }) {
      if (answers.device === undefined) return ask({ ask: 'device' });
      if (!answers.device) return dropped('No device answered.');
      // another model records nothing; a device that shows what the document has records nothing (only the time differs)
      const seen = lastSeenWrite(doc.doc, answers.device, new Date(command.at));
      if (!seen) return dropped('The workspace has what the device shows.');
      return makePlan('Recording device', [{ kind: 'edit', edit: { edit: 'lastSeen', seen } }], { job: false });
    },
  },
} satisfies RulesOf<'selectTarget' | 'deviceConnected'>;
