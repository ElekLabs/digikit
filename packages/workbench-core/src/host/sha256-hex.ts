/** A SHA-256 as 64 hex digits (the workspace's checks for firmware, card and checkpoint names). */
export const isSha256Hex = (v: string): boolean => /^[0-9a-fA-F]{64}$/.test(v);

/** The digest of a report folder name: 64 lowercase hex digits. */
export const isReportDigest = (v: string): boolean => /^[0-9a-f]{64}$/.test(v);
