export type GalleryCategory = 'deleted' | 'cache' | 'carved' | 'storage';
export interface GalleryItem {
  id: string;
  title: string;
  path: string;
  sourcePath: string;
  originalPath: string;
  provenance: string;
  category: GalleryCategory;
  badge: string;
  mediaType: string;
  status: string;
  dimensions?: string;
  sha256: string;
  dataUrl?: string | null;
}
export function classifyGalleryItem(kind: string, sourcePath?: string): { category: GalleryCategory; badge: string };
export function buildGallery(snapshot: {
  recovered_files?: Record<string, unknown>[];
  acquired_files?: Record<string, unknown>[];
}): GalleryItem[];
export function loadGalleryPreviews(
  items: GalleryItem[],
  read: (path: string) => Promise<string | null>,
  isCurrent: () => boolean,
  publish: (items: GalleryItem[]) => void
): Promise<void>;
export function recoveryOutcome(value: unknown): {
  warnings: string[];
  partial: boolean;
  output: string;
  manifest: string;
};
