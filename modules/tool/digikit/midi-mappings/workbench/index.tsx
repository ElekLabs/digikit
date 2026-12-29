import { definePage } from '@digi/module-ui';
import Panel from './Panel';

// the sidebar's icon: a knob and a fader
const ICON = 'M5 5.5A2.5 2.5 0 1 0 5.01 5.5ZM5 8L6.5 6.5M11.5 3V13M10 7H13';

export default definePage({ id: 'digikit/midi-mappings', api: 1, icon: ICON, Page: Panel });
