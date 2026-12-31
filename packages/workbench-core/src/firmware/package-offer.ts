// Which of the two package buttons the Transfer page shows.
import type { DkSession } from '@digi/dk-session';
import type { SystemPackage } from '../runtime/activate-system-package.ts';
import { moduleSupport, packageNotCurrent } from '../runtime/system-package.ts';
import type { PackageBackup } from './package-backup.ts';

export interface PackageOffer {
  /** Install System Package: no module support, another package on the card, or an update that is not finished. */
  install: boolean;
  /** Put Old Package Back: there is a copy and the card's package gives no module support. */
  back: boolean;
}

export async function packageOffer(
  session: DkSession,
  pkg: Pick<SystemPackage, 'bytes'>,
  backup: PackageBackup,
): Promise<PackageOffer> {
  const info = await session.info();
  const runs = await moduleSupport(info, () => session.modules());
  const pending = !!(await backup.read(info));
  return {
    install: !runs || pending || (await packageNotCurrent(session, info, pkg)),
    back: !runs && pending,
  };
}
