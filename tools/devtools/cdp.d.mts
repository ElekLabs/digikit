// Types of cdp.mjs for the TypeScript tests that drive the UI preview.
import type { ChildProcess } from 'node:child_process';

export function sleep(ms: number): Promise<void>;
export function chromePath(preferred?: string): string;
export class Cdp {
  /** The reply of a DevTools command: `T` is the shape the caller reads. */
  send<T = unknown>(method: string, params?: Record<string, unknown>): Promise<T>;
  ws: WebSocket;
}
export interface Tab {
  cdp: Cdp;
  id: string;
}
export function connect(port: number): Promise<Tab>;
export function closeTab(port: number, tab: Tab): Promise<void>;
export function launchChrome(port: number, preferred?: string): { process: ChildProcess; stop(): Promise<void> };
/** The value of a script run in the page: `T` is the shape the caller expects. */
export function evaluate<T = unknown>(cdp: Cdp, js: string): Promise<T>;
