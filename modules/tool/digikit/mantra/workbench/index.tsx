import { definePage } from '@digi/module-ui';
import Panel from './Panel';

// the sidebar's icon: six steps in a circle, three on (solid) and three off (hollow)
const ICON =
  'M6.9 2.7a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0-2.2 0M8 2.7h0M11.5 5.3a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0-2.2 0M12.6 5.3h0M11.3 10.6a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0-2.6 0M6.9 13.3a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0-2.2 0M8 13.3h0M2.1 10.7a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0-2.6 0M2.1 5.3a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0-2.6 0';

export default definePage({ id: 'digikit/mantra', api: 1, icon: ICON, Page: Panel });
