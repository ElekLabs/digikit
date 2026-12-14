// The persist step every write plans: the request, and the step text that names what is written. The executor's step timer turns the text into
// the job's detail and the Log line of its end ("Saving checkpoint: 1.2 s"), the same line every step with a text gets.
import { persistLabel, type PersistRequest } from '../../workspace/workspace-persister';
import type { Step } from '../plan';

/** The step that writes `request`; `extra` adds the recovery copy's record, or another text for a write that is a part of something else. */
export const persistStep = (
  request: PersistRequest,
  extra: { copy?: { digest: string | undefined }; text?: string } = {},
): Step => ({ kind: 'persist', text: `${persistLabel(request)}…`, ...request, ...extra });
