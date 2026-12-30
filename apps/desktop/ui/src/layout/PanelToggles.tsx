// The panel toggle buttons of the title bar: the sidebar, the instruments drawer and the inspector column. Each is an icon button with
// aria-pressed; its label and key are the command's (commands/command-table.ts), its state and its click are the router's.
import type { Platform } from '@digi/workbench-core/platform.ts';
import type { CommandRouter } from '../commands/command-router';
import { labelOf, type CommandId } from '../commands/command-table';
import { keyOf } from '../commands/shortcuts';
import { Icon } from '../icons';

export default function PanelToggle(props: {
  icon: string;
  /** The command the button runs: the shortcut hints read it too. */
  command: CommandId;
  router: CommandRouter;
  platform: Platform;
}) {
  const label = () => labelOf(props.command);
  return (
    <button
      type="button"
      class="tb-btn icon"
      aria-pressed={props.router.state(props.command).checked}
      aria-label={label()}
      data-shortcut={props.command}
      title={`${label()} (${keyOf(props.command, props.platform)})`}
      onClick={() => props.router.run(props.command)}
    >
      <Icon d={props.icon} />
    </button>
  );
}
