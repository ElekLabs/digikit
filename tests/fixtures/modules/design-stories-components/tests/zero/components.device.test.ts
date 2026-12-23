import { designStoriesTest } from '../../../design-stories/tests/section-test.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: ['dt2', 'dn2', 'st'],
  modules: ['test/design-stories-components'],
  sources: ['sdk/decl/imports/ui.toml', 'tests/fixtures/modules/design-stories/**/*'],
});

designStoriesTest('components');
