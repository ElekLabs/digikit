// The pure rules of the right-hand column's tabs (SidePanels.tsx, dock.ts).

export type InspectorTab = 'memory' | 'profile' | 'calibration';
export const TABS: InspectorTab[] = ['memory', 'profile', 'calibration'];
export const TAB_LABEL: Record<InspectorTab, string> = {
  memory: 'Memory',
  profile: 'Profile',
  calibration: 'Calibration',
};

/** What the column says while the emulator shows nothing: the boot is on its way, or no emulator runs. Nothing while it answers. */
export function inspectorNote(emulator: { answers: boolean; starting: boolean }): string | undefined {
  if (emulator.answers) return undefined;
  return emulator.starting ? 'Waiting for the emulator to start.' : 'The emulator is not running.';
}

/** The tab a column shows: the chosen one when the column offers it, else its first. */
export const shownTab = (chosen: InspectorTab, offered: InspectorTab[]): InspectorTab =>
  offered.includes(chosen) ? chosen : offered[0]!;
