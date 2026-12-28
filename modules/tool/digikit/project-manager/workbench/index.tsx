import { definePage } from '@digi/module-ui';
import Panel from './Panel';

// the sidebar's icon: a stack of folders
const ICON =
  'M1.5 6V14H12.5V7.5H7L5.5 6ZM3 3.5H7L8.5 5H14V11.5';

export default definePage({ id: 'digikit/project-manager', api: 1, icon: ICON, Page: Panel });
