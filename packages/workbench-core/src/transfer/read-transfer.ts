import { batch } from 'solid-js';
import { isDeviceId, runtimeDeviceIds } from '../data/device-profiles.ts';
import type { DeviceListing } from '../modules/device-listing.ts';
import type { TransferApp } from './app.ts';
import { reconcileLiveResults } from './live-ops.ts';
import { applyPendingAdd } from './pending-add.ts';
import { readLibrary } from './read-library.ts';
import { storageLine, type TransferView } from './transfer-core.ts';

/** Read what the mode shows, both sides: the device and the computer (the library, or the chosen samples folder). */
export async function readTransfer(app: TransferApp): Promise<void> {
  const { env } = app;
  const { target } = app.target;
  const { activeMode, browseDevice, browsing, lastView, setBrowseDevice, setDeviceInfo } = app.state;
  if (activeMode() === 'samples' && env.extras?.samples) return env.extras.samples.read();
  const readingTarget = target();
  const offline = app.target.libraryOnly();
  const current = () =>
    target() === readingTarget && activeMode() === 'modules' && app.target.libraryOnly() === offline;
  if (offline) {
    app.state.dropDevice();
    await readLibrary(app, browseDevice());
    return;
  }
  // A failure to load the reader is told by the library read; until it is there the device shows names and sizes.
  void app.backend.headers().then(app.state.setHeaderReader, () => {});
  // the library is not waited for: it loads and fails on its own
  let libraryFor = browseDevice();
  void readLibrary(app, libraryFor);
  // Keep the previous device rows during a refresh; only a first read shows the listing as it grows.
  const first = !lastView() || browsing();
  const show = (listing: DeviceListing) => {
    batch(() => {
      app.state.setDeviceListing(listing);
      const port = listing.info.port;
      setBrowseDevice(isDeviceId(port) ? port : ((env.libraryDevices ?? runtimeDeviceIds)[0] ?? ''));
      if (port !== libraryFor) {
        libraryFor = port;
        void readLibrary(app, port);
      }
    });
  };
  let listing: DeviceListing | undefined;
  try {
    listing = await app.backend.readDevice((partial) => {
      if (first && current()) show(partial);
    });
  } catch (e) {
    if (current()) app.state.dropDevice();
    throw e;
  }
  if (!listing || !current()) return;
  const read = listing;
  let view!: TransferView;
  batch(() => {
    show(read);
    view = lastView()!;
    // a result that the refreshed card contradicts (the module changed by itself, the file is gone) is not shown any more
    app.state.setLiveResults((old) => reconcileLiveResults(old, view));
    applyPendingAdd(app, view);
  });
  // no answer to a header read: the page does not ask again by itself (Try Again does)
  if (listing.error) app.state.setHalted(true);
  const name = await env.deviceName(view.device);
  // the device may have gone, or been read again, during the name lookup
  if (current() && app.state.deviceListing() === listing)
    setDeviceInfo({ name, runtime: view.runtime, storage: storageLine(view) });
}
