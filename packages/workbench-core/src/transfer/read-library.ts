import type { TransferApp } from './app.ts';
import { applyPendingAdd } from './pending-add.ts';

/**
 * Read the library alone: the files on the computer, nothing from a device. It is local work: no job, no wait on the target or on a device read,
 * and a device read that never answers does not hold it. The latest read wins. A failure leaves the last listing and is told on the library side.
 */
export async function readLibrary(app: TransferApp, device = app.state.libraryDevice()): Promise<void> {
  const { activeMode, isLatestLibraryRead, lastView, nextLibraryRead, setHeaderReader, setLibraryListing } = app.state;
  const { setLibraryReadError } = app.state;
  if (activeMode() !== 'modules') return;
  const id = nextLibraryRead();
  try {
    const library = await app.backend.listLibrary(device);
    const reader = await app.backend.headers();
    if (!isLatestLibraryRead(id) || activeMode() !== 'modules') return;
    setLibraryReadError(undefined);
    setHeaderReader(reader);
    setLibraryListing(library);
    const view = lastView();
    if (view) applyPendingAdd(app, view);
  } catch (e) {
    if (isLatestLibraryRead(id)) setLibraryReadError((e as Error).message ?? String(e));
  }
}
