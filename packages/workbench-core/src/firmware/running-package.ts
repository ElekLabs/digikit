// What the device runs now: whether a system package answers, and which one.
import type { DkInfoFull, DkSession } from '@digi/dk-session';
import { moduleSupport } from '../runtime/system-package.ts';
import type { Running } from './update-state.ts';

export async function readRunning(session: DkSession): Promise<{ info: DkInfoFull; running: Running }> {
  const info = await session.probe((q) => session.info(q), true);
  const support = await moduleSupport(info, () => session.modules());
  // an empty name or id says nothing
  const core = [info.core_name, info.image_id].find(Boolean) ?? undefined;
  return { info, running: { support, core, hash: support ? info.package?.fileHash : undefined } };
}
