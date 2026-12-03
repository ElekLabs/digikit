// The parts a page builds from to look like the rest of digikit: the workbench pages and the pages a module ships itself import them from here
// (`@digi/module-ui/ui`). Importing a part brings its stylesheet and the tokens in `settings.css` (spacing `--sp-1` to `--sp-6`, the type scale
// `--set-t-*`, `.set-btn`, `.set-switch`, `.set-select`). The colours come from the host's palette tokens.
export { default as ErrorLine } from './ErrorLine.tsx';
export { default as KeyCap, keyCaps } from './KeyCap.tsx';
export { default as PathText, splitPath, copyToClipboard, type PathTextProps } from './PathText.tsx';
export { default as SettingRow, type SettingRowProps } from './SettingRow.tsx';
export { default as SettingsGroup, type SettingsGroupProps } from './SettingsGroup.tsx';
export { default as SettingsSubhead } from './SettingsSubhead.tsx';
export { default as StatusChip, type ChipTone } from './StatusChip.tsx';
export { fileManagerName, type FileManagerPlatform } from './file-manager-name.ts';
import './settings.css';
