// How serious a Log line is, for everything that writes one: the app's Log panel (`error` and `warn` mark a line, `debug` shows only when the panel's
// Debug toggle is on), the job lines of the shared pages and the records of the native side.
export const LOG_LEVELS = ['error', 'warn', 'info', 'debug'] as const;
export type LogLevel = (typeof LOG_LEVELS)[number];
