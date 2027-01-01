// The card of the oldest release: its system package, modules, services and port file, built by the targets of that commit.
import { join } from 'node:path';
import { CELLS } from './device-inputs.mjs';
import { keep, LINKED_PACKAGES, run, unlink } from './oldest-core-store.mjs';

const DEVICES = ['dt2', 'dn2'];
const MODULES = ['digikit/debug', 'digikit/remote', 'test/dyn-fx-gain', 'test/sine', 'test/shortcut-demo'];
const SERVICES = ['fx', 'machines', 'project', 'sequencer', 'shortcuts'];
const CARD = [
  'system.dksp',
  ...MODULES.map((id) => `${id.split('/').at(-1)}.dkm`),
  ...SERVICES.map((name) => `${name}.dks`),
  'port.dkport',
];

export const CARD_EXTENSIONS = CARD.map((name) => `card.${name}`);
export const hasCard = (image) => DEVICES.includes(image.device);

const portFile = (folder, device) => {
  const version = CELLS.find((cell) => cell.dev === device).ver;
  return join(folder, `${device}-${version}.dkport`);
};

/** The card files of the release in `tree`, by the targets of that commit, into the store of each of `images`. */
export const buildCard = (tree, images) => {
  const services = SERVICES.map((name) => `core/services/${name}`);
  const env = { ...process.env, NX_DAEMON: 'false', NX_PARALLEL: '2' };
  delete env.NX_WORKSPACE_ROOT_PATH;
  // nx loads the packages of the tree by name, which the links of this checkout do not give: the tree gets its own, from the pnpm store
  for (const name of LINKED_PACKAGES) unlink(join(tree, name));
  run('pnpm', ['install', '--offline', '--frozen-lockfile'], tree, env);
  const nx = (target, projects) =>
    run(
      'node_modules/.bin/nx',
      ['run-many', '-t', target, '-p', projects.join(','), '--output-style=static'],
      tree,
      env,
    );
  nx('pack', [...MODULES, ...services]);
  nx('package', ['core/runtime']);
  nx('ports', ['patchkit']);
  for (const image of images) {
    const packed = join(tree, 'dist/modules', image.device);
    for (const name of CARD) {
      let from = join(packed, name);
      if (name === 'system.dksp') from = join(tree, 'dist/syspkg/runtime/system.dksp');
      if (name === 'port.dkport') from = portFile(join(tree, 'dist/ports'), image.device);
      keep(image, from, `card.${name}`);
    }
  }
};
