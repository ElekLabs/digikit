import { definePage } from '@digi/module-ui';
import Panel from './Panel';

// the sidebar's icon: a keyboard
const ICON = 'M1.5 4H14.5V12H1.5ZM4 6.5H4.1M6.7 6.5H6.8M9.3 6.5H9.4M12 6.5H12.1M5 9.5H11';

export default definePage({ id: 'digikit/shortcut-manager', api: 1, icon: ICON, Page: Panel });
