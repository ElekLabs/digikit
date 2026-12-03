// The pure rules of the right-hand column's tabs (SidePanels.tsx, dock.ts).

export type InspectorTab = 'memory' | 'profile' | 'calibration';
export const TABS: InspectorTab[] = ['memory', 'profile', 'calibration'];
export const TAB_LABEL: Record<InspectorTab, string> = {
  memory: 'Memory',
  profile: 'Profile',
  calibration: 'Calibration',
};

/** The tab a column shows: the chosen one when the column offers it, else its first. */
export const shownTab = (chosen: InspectorTab, offered: InspectorTab[]): InspectorTab =>
  offered.includes(chosen) ? chosen : offered[0]!;
