import { definePage } from '@digi/module-ui';
import Panel from './Panel';

// the sidebar's icon: eight steps in a circle
const ICON =
  'M7.3 2.5a.7 .7 0 1 0 1.4 0a.7 .7 0 1 0-1.4 0M11.2 4.1a.7 .7 0 1 0 1.4 0a.7 .7 0 1 0-1.4 0M12.8 8a.7 .7 0 1 0 1.4 0a.7 .7 0 1 0-1.4 0M11.2 11.9a.7 .7 0 1 0 1.4 0a.7 .7 0 1 0-1.4 0M7.3 13.5a.7 .7 0 1 0 1.4 0a.7 .7 0 1 0-1.4 0M3.4 11.9a.7 .7 0 1 0 1.4 0a.7 .7 0 1 0-1.4 0M1.8 8a.7 .7 0 1 0 1.4 0a.7 .7 0 1 0-1.4 0M3.4 4.1a.7 .7 0 1 0 1.4 0a.7 .7 0 1 0-1.4 0';

export default definePage({ id: 'digikit/mantra', api: 1, icon: ICON, Page: Panel });
