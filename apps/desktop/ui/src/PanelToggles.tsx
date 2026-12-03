// The panel toggle buttons of the title bar: the sidebar, the instruments drawer and the inspector column. Each is an icon button with
// aria-pressed; the state lives with the panel's owner (the shell passes it in). Phase 4 replaces the owners with a dock.
import { Icon } from './icons';

export default function PanelToggle(props: {
  label: string;
  icon: string;
  pressed: boolean;
  /** The formatted shortcut, shown in the tooltip. */
  shortcut: string;
  onToggle(): void;
}) {
  return (
    <button
      type="button"
      class="tb-btn icon"
      aria-pressed={props.pressed}
      aria-label={props.label}
      title={`${props.label} (${props.shortcut})`}
      onClick={() => props.onToggle()}
    >
      <Icon d={props.icon} />
    </button>
  );
}
