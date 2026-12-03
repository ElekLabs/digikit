// A small state label: Found, Default, Custom, Missing, Optional, Matches target. The tone sets the colour from the palette tokens.
import type { JSX } from 'solid-js';
import './StatusChip.css';

export type ChipTone = 'ok' | 'bad' | 'warn' | 'neutral' | 'muted';

export default function StatusChip(props: { tone: ChipTone; children: JSX.Element }) {
  return <span class={`status-chip ${props.tone}`}>{props.children}</span>;
}
