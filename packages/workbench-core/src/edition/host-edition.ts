// The edition of a running app: the host says which one runs (`Host.edition()`). The app awaits this while it is built, before anything can boot,
// so a boot at startup sees the real lists. A host that fails or stays silent past the bound does not stop the app: it starts as the user
// edition (the one that installs nothing by default) and the result carries the failure for the app to tell the user.
import type { Host } from '../host/host.ts';
import { createEdition, type Edition, type SupportsDevice } from './edition.ts';

/** How long the window waits for the host to name its edition. */
export const HOST_EDITION_TIMEOUT_MS = 10_000;

/** The edition to run with, and why it is the user edition when the host could not name one. */
export interface ResolvedEdition {
  edition: Edition;
  failure?: Error;
}

export async function resolveEdition(host: Pick<Host, 'edition'>, supports: SupportsDevice): Promise<ResolvedEdition> {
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
    return { edition: createEdition((await Promise.race([host.edition(), silent])).kind, supports) };
  } catch (e) {
    return {
      edition: createEdition('user', supports),
      failure: e instanceof Error ? e : new Error(String(e)),
    };
  } finally {
    clearTimeout(timer);
  }
}

/** The text of the error notice for a failed edition call. */
export const editionFailureText = (failure: Error): string =>
  `The edition of the app could not be read, so it runs as the user edition. ${failure.message}`;
