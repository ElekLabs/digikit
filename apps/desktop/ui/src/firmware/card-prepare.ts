// The card of a new emulator workspace, prepared before its first boot: the plan of what the after-boot install would put on it (`planCard`), for the
// firmware the workspace will boot. The page works out WHAT (the system package, the services, the port file, the modules and their selection); the host
// writes the files into the card it builds. A module the page compiled has no file in the host's library: it is kept there first (`library.storeModule`),
// so the plan names a file the host can read. A plan that cannot be made leaves the card as it is: its after-boot install runs and says why it fails.
import { buildLibrary } from '@digi/workbench-core/firmware/default-modules-session.ts';
import { cardRequest, planCard } from '@digi/workbench-core/firmware/card-plan.ts';
import type { ModuleInstaller } from '@digi/workbench-core/firmware/module-installer.ts';
import type { FirmwareHost, LibraryHost } from '@digi/workbench-core/host/host.ts';
import type { CardRequest, WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import type { SystemPackage } from '@digi/workbench-core/runtime/activate-system-package.ts';
import type { TransferApp } from '@digi/workbench-core/transfer/app.ts';
import { WAITING_NOTE } from '@digi/workbench-core/library/wasm/waiting-compiler.ts';
import { errorText } from '@digi/error-text';

export interface CardPrepareDeps {
  firmware: Pick<FirmwareHost, 'identity'>;
  library: Pick<LibraryHost, 'storeModule'>;
  workspace: Pick<WorkspaceHost, 'driveSelection'>;
  installer: Pick<ModuleInstaller, 'ticked'>;
  /** The built system package; absent where the app has none. */
  systemPackage: (() => Promise<SystemPackage>) | undefined;
  transfer(): Pick<TransferApp, 'loadCompiled' | 'installDeps' | 'headers' | 'env'>;
  log(text: string, detail?: string): void;
}

/** The request for the card of a workspace of `path` booted with the runtime on, or none when the card has nothing to be prepared with. `note` is told when it waits for the compiler build. */
export type PrepareCard = (
  path: string,
  runtime: boolean,
  note?: (text: string) => void,
) => Promise<CardRequest | undefined>;

export function createCardPrepare(deps: CardPrepareDeps): PrepareCard {
  return async (path, runtime, note) => {
    // a stock image with the runtime patched in: the only boot that installs the package and the defaults after it
    const image = runtime ? await deps.firmware.identity?.(path) : undefined;
    if (!image?.fwId || !deps.systemPackage) return undefined;
    try {
      const { device } = image;
      const pkg = await deps.systemPackage();
      const transfer = deps.transfer();
      const ids = deps.installer.ticked(device);
      const unsubscribe = transfer.env.library.onNote?.((text) => {
        if (text === WAITING_NOTE) note?.(text);
      });
      const built = await buildLibrary(
        (want, emit) => transfer.loadCompiled(device, want, emit),
        ids,
        () => {},
      ).finally(() => unsubscribe?.());
      const installDeps = await transfer.installDeps(device);
      if (!installDeps) return undefined;
      // a module compiled by the page is kept in the host's library as `<id>.dkm`: the file the plan names
      const library = await Promise.all(
        built.library.map(async (m) => {
          if (!ids.includes(m.id) || m.entry || built.failures[m.id] !== undefined || m.bytes.length === 0) return m;
          await deps.library.storeModule(device, m.id, m.bytes);
          return { ...m, entry: `${m.id}.dkm` };
        }),
      );
      const card = await planCard(
        { device, defaults: true, systemPackage: { read: async () => pkg, identity: { device } } },
        deps.installer,
        {
          library,
          failures: built.failures,
          deps: installDeps,
          reader: await transfer.headers(),
          identity: { version: pkg.runtime, fingerprint: null, fw: image.fwId },
          selected: await deps.workspace.driveSelection(device),
        },
      );
      return cardRequest(card);
    } catch (e) {
      deps.log('The card was not prepared before its first boot; its install runs after the boot', errorText(e));
      return undefined;
    }
  };
}
