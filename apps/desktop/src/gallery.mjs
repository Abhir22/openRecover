const provenanceKinds = new Set([
  'windows_recycle_bin', 'deleted_or_trash', 'filesystem_deleted',
  'thumbnail_cache', 'carved_container', 'thumbdata_container', 'filesystem_scan', 'orphaned_media'
]);

const text = value => typeof value === 'string' ? value : '';
const basename = value => value.replace(/\\/g, '/').split('/').filter(Boolean).pop() || value;

function provenanceDetails(value) {
  const match = /^([a-z_]+):(.*)$/s.exec(value);
  return match && provenanceKinds.has(match[1])
    ? { kind: match[1], path: match[2] }
    : { kind: value, path: '' };
}

export function classifyGalleryItem(kind, sourcePath = '') {
  const parts = sourcePath.toLowerCase().replace(/\\/g, '/').split('/').filter(Boolean);
  const name = parts.at(-1) || '';
  const trash = parts.some(part => ['$recycle.bin', '.trash', '.trashbin', '.globaltrash', 'trash', 'trashbin'].includes(part) || part.startsWith('.trashed-'));
  const cache = parts.some(part => ['cache', '.cache', '.thumbnail', '.thumbnails', '.thumbs', 'thumb', 'thumbsmall', 'localthumbnailfile', 'gallery_disk_cache', 'image_manager_disk_cache', 'searchcache'].includes(part) || part.startsWith('.thumbdata') || part.startsWith('.thumbcache') || part.startsWith('thumbcache_'));
  const pending = name.startsWith('.pending-');
  const orphan = parts.includes('lost.dir');
  if (kind === 'carved_container' || /signature|carv/i.test(kind)) return { category: 'carved', badge: 'CARVED · DELETION UNKNOWN' };
  if (kind === 'windows_recycle_bin' || parts.includes('$recycle.bin')) return { category: 'deleted', badge: 'DELETED · RECYCLE BIN' };
  if (kind === 'filesystem_deleted') return { category: 'deleted', badge: 'DELETED · FILESYSTEM' };
  if (trash) return { category: 'deleted', badge: 'TRASH' };
  if (cache || kind === 'thumbnail_cache' || kind === 'thumbdata_container') return { category: 'cache', badge: 'CACHE · DELETION UNCONFIRMED' };
  if (pending) return { category: 'storage', badge: 'PENDING MEDIA' };
  if (orphan || kind === 'orphaned_media') return { category: 'storage', badge: 'ORPHANED FILE · DELETION UNKNOWN' };
  if (kind === 'deleted_or_trash') return { category: 'deleted', badge: 'DELETED / TRASH' };
  return { category: 'storage', badge: 'SOURCE FILE' };
}

export function recoveryOutcome(value) {
  const outcome = value && typeof value === 'object' ? value : {};
  const acquisition = outcome.acquisition || {};
  const warnings = Array.isArray(outcome.warnings) ? outcome.warnings.map(String) : [];
  const failures = Array.isArray(acquisition.failed_operations) ? acquisition.failed_operations : [];
  const skipped = Array.isArray(acquisition.skipped_operations) ? acquisition.skipped_operations : [];
  const partial = warnings.length > 0 || failures.length > 0 || skipped.length > 0;
  for (const failure of failures) {
    warnings.push(`Failed: ${text(failure.operation) || 'acquisition'}${failure.source_path ? ` (${failure.source_path})` : ''}: ${text(failure.error) || 'Unknown error'}`);
  }
  warnings.push(...skipped.map(value => `Skipped: ${value}`));
  if (Array.isArray(acquisition.notes)) warnings.push(...acquisition.notes.map(value => `Note: ${value}`));
  return { warnings, partial, output: text(outcome.output), manifest: text(outcome.manifest) };
}

export function buildGallery(snapshot) {
  const items = [];
  for (const [index, row] of (snapshot.recovered_files || []).entries()) {
    const path = text(row.path);
    if (!path) continue;
    const provenance = text(row.provenance);
    const legacy = provenanceDetails(provenance);
    const legacyCarved = !text(row.source_path) && /@0x[0-9a-f]+$/i.test(legacy.path);
    const sourcePath = text(row.source_path) || (legacyCarved ? legacy.path.replace(/@0x[0-9a-f]+$/i, '') : legacy.path);
    const originalPath = text(row.original_path)
      || (!legacyCarved && legacy.kind === 'windows_recycle_bin' && !/\$recycle\.bin/i.test(legacy.path) ? legacy.path : '');
    const classification = classifyGalleryItem(legacyCarved ? 'carved_container' : legacy.kind, sourcePath);
    items.push({
      id: `rec-${row.id ?? index}`, path, sourcePath, originalPath, provenance,
      title: basename(originalPath || (classification.category !== 'carved' ? sourcePath : '') || path),
      ...classification,
      mediaType: (text(row.media_type) || 'MEDIA').toUpperCase(),
      status: text(row.status) || 'unknown',
      dimensions: row.width && row.height ? `${row.width}×${row.height}` : undefined,
      sha256: text(row.sha256)
    });
  }
  for (const [index, row] of (snapshot.acquired_files || []).entries()) {
    const path = text(row.local_path);
    if (!path) continue;
    const sourcePath = text(row.source_path);
    items.push({
      id: `acq-${row.id ?? index}`, path, sourcePath, originalPath: '',
      provenance: text(row.category), title: basename(sourcePath || path),
      ...classifyGalleryItem(text(row.category), sourcePath),
      mediaType: (basename(path).split('.').pop() || 'MEDIA').toUpperCase(),
      status: 'acquired', sha256: text(row.sha256)
    });
  }
  // Equal bytes at different paths are separate evidence records, not duplicates.
  const order = { deleted: 0, cache: 1, carved: 2, storage: 3 };
  return items.sort((a, b) => order[a.category] - order[b.category]);
}

export async function loadGalleryPreviews(items, read, isCurrent, publish) {
  for (let index = 0; index < items.length; index++) {
    if (!isCurrent()) return;
    const item = items[index];
    let dataUrl;
    try { dataUrl = await read(item.path); } catch { dataUrl = null; }
    if (!isCurrent()) return;
    item.dataUrl = dataUrl;
    if (index % 6 === 0 || index === items.length - 1) publish([...items]);
  }
}
