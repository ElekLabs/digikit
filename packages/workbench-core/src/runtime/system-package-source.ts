import {
  FlashNeededError,
  type InstallAnswer,
  type SystemPackage,
  type SystemPackagePlanInput,
} from './activate-system-package.ts';

/** The bytes that follow the version in an envelope with flash facts (patchkit `syspkg/envelope.rs`). */
const FACTS_MAGIC = 'DKFL';

/**
 * The system package from its envelope (`patchkit syspkg envelope`): the packed runtime version, the package's flash facts when it has them,
 * the package. Each app gives its own bytes source and planner; the checks and the message are shared.
 */
export async function readSystemPackage(
  bytes: () => Promise<ArrayBuffer | undefined>,
  planner: (input: SystemPackagePlanInput) => Promise<InstallAnswer>,
): Promise<SystemPackage> {
  const plan = async (input: SystemPackagePlanInput) => {
    const answer = await planner(input);
    if ('flashNeeded' in answer) throw new FlashNeededError(answer.flashNeeded);
    return answer.actions;
  };
  const buffer = await bytes();
  const truncated = () =>
    new Error('The system package is missing or truncated. Rebuild it from the committed runtime objects.');
  if (!(buffer instanceof ArrayBuffer) || buffer.byteLength <= 4) throw truncated();
  const view = new DataView(buffer);
  let at = 4;
  let facts = '';
  if (buffer.byteLength > 12 && new TextDecoder().decode(new Uint8Array(buffer, 4, 4)) === FACTS_MAGIC) {
    const length = view.getUint32(8);
    if (12 + length >= buffer.byteLength) throw truncated();
    facts = new TextDecoder().decode(new Uint8Array(buffer, 12, length));
    at = 12 + length;
  }
  return { runtime: view.getUint32(0), bytes: new Uint8Array(buffer, at), facts, plan };
}
