// What a Save or a Reset did, as the page shows it.
import type { QueryOutcome } from '@digi/module-ui';
import { Refusal, type WriteReply } from './gen/shortcuts_pb.js';
import { SAVE_PROJECT_TEXT, queryErrorText, refusalText } from './shortcut-text';

export interface WriteResult {
  /** The device changed the keys, all of them or part. */
  saved: boolean;
  /** What to tell the user; empty when there is nothing to say. */
  text: string;
  /** The text says that something is wrong. */
  failed: boolean;
}

export function writeResult(out: QueryOutcome<WriteReply>): WriteResult {
  if (!out.ok) return { saved: false, failed: true, text: `Not saved. ${queryErrorText(out.error)}` };
  const { refusal, saveProject } = out.value;
  if (refusal === Refusal.NONE) return { saved: true, failed: false, text: saveProject ? SAVE_PROJECT_TEXT : '' };
  return { saved: refusal === Refusal.NOT_IN_THIS_PROJECT, failed: true, text: refusalText(refusal) };
}
