// Types of cdp.mjs for the TypeScript tests that drive the UI preview.
import type { ChildProcess } from 'node:child_process';

export function sleep(ms: number): Promise<void>;
export function chromePath(preferred?: string): string;
export class Cdp {
  send(method: string, params?: Record<string, unknown>): Promise<any>;
  ws: WebSocket;
}
export interface Tab {
  cdp: Cdp;
  id: string;
}
export function connect(port: number): Promise<Tab>;
export function closeTab(port: number, tab: Tab): Promise<void>;
export function launchChrome(port: number, preferred?: string): { process: ChildProcess; stop(): Promise<void> };
export function evaluate(cdp: Cdp, js: string): Promise<any>;
