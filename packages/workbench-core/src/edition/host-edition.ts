// The edition of a running app: the host says which one runs (`Host.edition()`). The app awaits this while it is built, before anything can boot,
// so a boot at startup sees the real lists. It is the one native answer the window waits for: the edition decides which modules a new card
// gets, so a guess would install the wrong set. A host that fails or stays silent past the bound is an error the loading screen shows.
import type { Host } from '../host/host.ts';
import { createEdition, type Edition, type SupportsDevice } from './edition.ts';

/** How long the window waits for the host to name its edition. */
export const HOST_EDITION_TIMEOUT_MS = 10_000;

export async function resolveEdition(host: Pick<Host, 'edition'>, supports: SupportsDevice): Promise<Edition> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const silent = new Promise<never>((_, reject) => {
    timer = setTimeout(
      () =>
        reject(
          new Error(`The app did not name its edition within ${HOST_EDITION_TIMEOUT_MS / 1000} s (host edition call).`),
        ),
      HOST_EDITION_TIMEOUT_MS,
    );
  });
  try {
    return createEdition((await Promise.race([host.edition(), silent])).kind, supports);
  } finally {
    clearTimeout(timer);
  }
}
