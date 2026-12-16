export function hasGallery(manifest: { machine?: unknown[] }): boolean;
export function galleryGaps(
  manifest: Record<string, unknown>,
  gallery: Record<string, unknown>,
  file: string,
): string[];
