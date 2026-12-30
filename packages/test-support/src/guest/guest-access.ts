import type { Session } from '../device/session.ts';

export const rpc = <T>(session: Session, method: string, params?: Record<string, unknown>) =>
  session.client.call<T>(method, params);
