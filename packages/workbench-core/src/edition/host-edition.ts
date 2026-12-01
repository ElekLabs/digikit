// The edition of a running app: the host says which one runs (`Host.edition()`). The app awaits this while it is built, before anything can boot,
// so a boot at startup sees the real lists. A host that cannot say gets the user edition (no defaults), so nothing is installed by mistake.
import type { Host } from '../host/host.ts';
import { createEdition, type Edition, type EditionKind, type SupportsDevice } from './edition.ts';

export async function resolveEdition(host: Pick<Host, 'edition'>, supports: SupportsDevice): Promise<Edition> {
  let kind: EditionKind = 'user';
  try {
    kind = (await host.edition()).kind;
  } catch {
    // the user edition stays
  }
  return createEdition(kind, supports);
}
