// What the two lists and the port line say of a damaged card file.
import { expect, test } from 'vitest';
import { portLine } from '../src/transfer/pane-groups.ts';
import { deviceTags, localTags } from '../src/transfer/transfer-core.ts';
import type { TransferRow, TransferView } from '../src/modules/transfer-types.ts';

const row: TransferRow = {
  id: 'digikit/one',
  card_path: 'modules/machine/digikit-one.dkm',
  name: 'digikit/one',
  group: 'Machines',
  test: false,
  version: '0.1.0',
  file_size: 900,
  on_card: 'other version',
  damaged: true,
  loaded: false,
};

test('a damaged file is damaged, not out of date and not a different build', () => {
  expect(localTags(row).map((t) => t.text)).toEqual(['damaged']);
  expect(deviceTags(row).map((t) => t.text)).toEqual(['damaged']);
});

test('a module whose service is damaged needs that service', () => {
  const needs: TransferRow = {
    ...row,
    damaged: false,
    on_card: 'yes',
    card_services: [{ label: 'fx service', state: 'damaged', path: 'services/fx.dks' }],
  };
  expect(deviceTags(needs).map((t) => t.text)).toEqual(['needs fx']);
});

test('a damaged port file is no port', () => {
  const port: TransferRow = { ...row, id: null, card_path: 'ports/dt-1.dkport', group: null, on_card: 'yes' };
  const view = { modules: [], card_only: [port] } as unknown as TransferView;
  expect(portLine(view)).toEqual({ state: 'missing', text: 'port file damaged', stale: [] });
});
