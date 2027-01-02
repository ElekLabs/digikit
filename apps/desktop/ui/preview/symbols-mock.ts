import { previewHome } from './preview-home';
import type { SymbolsHost } from '@digi/workbench-core/host/host.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createFirmwareSymbols } from '../src/firmware/firmware-symbols';
import { stockFirmware } from '@digi/devices';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { createFakeExplore } from '@digi/workbench-core/host/fake-firmware-index.ts';

export const previewSymbolImage = { device: 'dt2', firmware: '1.17', sha256: 'a'.repeat(64) };

const releases = [
  { ...previewSymbolImage, root: `${previewHome}/src/digikit/out/firmware/dt2-1.17` },
  { device: 'dn2', firmware: '1.12', sha256: 'b'.repeat(64), root: `${previewHome}/src/digikit/out/firmware/dn2-1.12` },
].map(({ root, ...image }) => ({
  ...image,
  defaults: {
    cf: `${root}/main/firmware.sqlite`,
    sharc: `${root}/dsp/firmware.sqlite`,
    catalog: `${root}/dsp/review.html`,
  },
}));

/** The signal path is of a real release: the fake emulator runs the newest one of the device, and `other`
 * shows another one beside it. A capture names the firmware by its hash. */
function showPathDevice(explore: ReturnType<typeof createFakeExplore>, id?: string | null, other?: string | null) {
  const device = registry.devices.find((candidate) => candidate.id === id);
  const stock = device && stockFirmware(device);
  if (!device || !stock) return;
  Object.assign(previewSymbolImage, { device: device.id, firmware: stock.version, sha256: stock.sha256 });
  const shown = device.firmware.find((firmware) => firmware.version === other) ?? stock;
  explore.releases = async () => [{ device: device.id, firmware: shown.version, sha256: shown.sha256 }];
}

/** `withReleases`: the per-release lists of the desktop app (the ColdFire and SHARC databases found, the SHARC catalog's address map missing). */
export function createPreviewSymbols(
  withReleases = false,
  noMain = false,
  pathDevice?: string | null,
  pathRelease?: string | null,
): SymbolsHost {
  const explore = createFakeExplore({ noMain, filler: 1500 });
  showPathDevice(explore, pathDevice, pathRelease);
  return { ...createSymbols(withReleases), explore };
}

function createSymbols(withReleases: boolean): SymbolsHost {
  const paths = {
    cf: `${previewHome}/symbols/coldfire.sqlite`,
    sharc: `${previewHome}/symbols/sharc.sqlite`,
    map: `${previewHome}/symbols/firmware.json`,
  };
  let pickedMap = false;
  return createFirmwareSymbols(memoryKeyValue(), {
    releases: withReleases ? async () => releases : undefined,
    async pick(kind) {
      if (kind === 'catalog') return null;
      if (kind === 'map') {
        if (pickedMap) return null;
        pickedMap = true;
      }
      return paths[kind];
    },
    async read(kind, path) {
      if (withReleases && kind === 'catalog')
        throw new Error(
          `${path.replace('review.html', 'review.addrmap.json')}: No such file or directory (os error 2)`,
        );
      if (withReleases) {
        const release = releases.find(({ defaults }) => Object.values(defaults).includes(path)) ?? releases[0];
        if (!release) throw new Error('the preview has no firmware releases');
        const json = JSON.stringify({
          format: 'dk-addrmap',
          version: 1,
          kind: 'dev',
          key: { device: release.device, firmware: release.firmware, image_sha256: release.sha256 },
          entries: [
            { cpu: kind === 'sharc' ? 'sharc' : 'cf', addr: 4096, size: 32, name: 'preview_function', layer: 'fw' },
          ],
        });
        return [{ device: release.device, firmware: release.firmware, sha256: release.sha256, json }];
      }
      if (kind === 'sharc') throw new Error('The file is missing the SHARC symbols table.');
      const { device, firmware, sha256 } =
        kind === 'cf' ? previewSymbolImage : { device: 'dn2', firmware: '1.12', sha256: 'b'.repeat(64) };
      const json = JSON.stringify({
        format: 'dk-addrmap',
        version: 1,
        kind: 'dev',
        key: { device, firmware, image_sha256: sha256 },
        entries: [{ cpu: 'cf', addr: 4096, size: 32, name: 'preview_function', layer: 'fw' }],
      });
      return [{ device, firmware, sha256, json }];
    },
  });
}
