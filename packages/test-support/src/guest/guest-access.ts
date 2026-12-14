import { type Session } from '../device/index.ts';

export const rpc = <T>(session: Session, method: string, params?: Record<string, unknown>) =>
  session.client.call<T>(method, params);
