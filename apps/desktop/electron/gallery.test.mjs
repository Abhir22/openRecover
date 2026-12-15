import test from 'node:test';
import assert from 'node:assert/strict';
import { buildGallery, classifyGalleryItem, loadGalleryPreviews, recoveryOutcome } from '../src/gallery.mjs';

test('retains equal content at separate paths and acquired records', () => {
  const items = buildGallery({
    recovered_files: [
      { id: 1, path: 'C:/out/a.jpg', source_path: 'D:/a.jpg', sha256: 'same' },
      { id: 2, path: 'C:/out/b.jpg', source_path: 'D:/b.jpg', sha256: 'same' }
    ],
    acquired_files: [{ id: 3, local_path: 'C:/out/phone.jpg', source_path: '/sdcard/DCIM/a.jpg', sha256: 'same' }]
  });
  assert.equal(items.length, 3);
  assert.deepEqual(items.map(item => item.sourcePath), ['D:/a.jpg', 'D:/b.jpg', '/sdcard/DCIM/a.jpg']);
});

test('uses original metadata paths and never classifies from output folder names', () => {
  const [item] = buildGallery({ recovered_files: [{ id: 1, path: 'C:/trash/carved_container/a.jpg', original_path: 'D:/Photos/family.jpg', source_path: 'D:/Photos/family.jpg', provenance: 'filesystem_scan:D:/Photos/family.jpg' }] });
  assert.equal(item.title, 'family.jpg');
  assert.equal(item.category, 'storage');
  assert.equal(item.originalPath, 'D:/Photos/family.jpg');
  const [legacy] = buildGallery({ recovered_files: [{ path: 'C:/out/a.jpg', provenance: 'windows_recycle_bin:D:\\Photos\\old.jpg' }] });
  assert.equal(legacy.originalPath, 'D:\\Photos\\old.jpg');
  assert.equal(legacy.title, 'old.jpg');
  assert.equal(legacy.category, 'deleted');
});

test('does not assert deletion for cache, carved, pending or orphaned evidence', () => {
  assert.equal(classifyGalleryItem('deleted_or_trash', '/sdcard/Android/data/cleaner/cache/.thumbnail/a').category, 'cache');
  assert.equal(classifyGalleryItem('carved_container', '/sdcard/DCIM/.thumbdata4').category, 'carved');
  assert.equal(classifyGalleryItem('carved_container', 'D:/$Recycle.Bin/$Rcache.bin').category, 'carved');
  assert.equal(classifyGalleryItem('carved_container', 'D:/disk.img').category, 'carved');
  assert.equal(classifyGalleryItem('deleted_or_trash', '/sdcard/DCIM/.pending-123-a.jpg').category, 'storage');
  assert.equal(classifyGalleryItem('deleted_or_trash', '/sdcard/LOST.DIR/123').category, 'storage');
  assert.equal(classifyGalleryItem('filesystem_scan', 'D:/not.trash/photos/a.jpg').category, 'storage');
  assert.equal(classifyGalleryItem('filesystem_scan', 'D:/$Recycle.Bin/$Rabc.jpg').category, 'deleted');
  assert.equal(classifyGalleryItem('filesystem_deleted', '/DCIM/old.jpg').category, 'deleted');
});

test('carved cache entries retain their distinct offset filenames', () => {
  const [item] = buildGallery({ recovered_files: [{ path: 'C:/out/000032.jpg', source_path: '/sdcard/.thumbdata4', provenance: 'carved_container:/sdcard/.thumbdata4' }] });
  assert.equal(item.title, '000032.jpg');
  assert.equal(item.category, 'carved');
  const [orphan] = buildGallery({ recovered_files: [{ path: 'C:/out/3.jpg', provenance: 'orphaned_media:/sdcard/LOST.DIR/3' }] });
  assert.equal(orphan.sourcePath, '/sdcard/LOST.DIR/3');
  assert.equal(orphan.category, 'storage');
  const [legacy] = buildGallery({ recovered_files: [{ path: 'C:/out/offset_16.jpg', provenance: 'windows_recycle_bin:D:/old-cache.bin@0x10' }] });
  assert.equal(legacy.sourcePath, 'D:/old-cache.bin');
  assert.equal(legacy.originalPath, '');
  assert.equal(legacy.category, 'carved');
  assert.equal(legacy.title, 'offset_16.jpg');
});

test('reports acquisition failures and omissions alongside scan warnings and output', () => {
  const outcome = recoveryOutcome({
    output: 'C:/out/run', manifest: 'C:/out/run/recovery-manifest.json', warnings: ['Source was unreadable'],
    acquisition: {
      failed_operations: [{ operation: 'copy', source_path: '/sdcard/old.jpg', error: 'denied' }],
      skipped_operations: ['Private storage unavailable'], notes: ['Cache does not confirm deletion']
    }
  });
  assert.equal(outcome.partial, true);
  assert.equal(outcome.output, 'C:/out/run');
  assert.equal(outcome.manifest, 'C:/out/run/recovery-manifest.json');
  assert.equal(outcome.warnings.length, 4);
  assert.match(outcome.warnings[1], /copy.*old.jpg.*denied/);
  assert.match(outcome.warnings[2], /Skipped: Private storage/);
  assert.equal(recoveryOutcome({ warnings: [] }).partial, false);
});

test('preview errors do not prevent subsequent items from loading', async () => {
  const items = buildGallery({ recovered_files: [{ path: 'bad.jpg' }, { path: 'ok.jpg' }] });
  let published;
  await loadGalleryPreviews(items, async path => {
    if (path === 'bad.jpg') throw new Error('missing file');
    return 'data:image/jpeg;base64,ok';
  }, () => true, value => { published = value; });
  assert.equal(published[0].dataUrl, null);
  assert.equal(published[1].dataUrl, 'data:image/jpeg;base64,ok');
});

test('discarded case hydration cannot publish or read another preview', async () => {
  const items = buildGallery({ recovered_files: [{ path: 'old1.jpg' }, { path: 'old2.jpg' }] });
  let current = true;
  let reads = 0;
  let publishes = 0;
  await loadGalleryPreviews(items, async () => { reads++; current = false; return 'stale'; }, () => current, () => { publishes++; });
  assert.equal(reads, 1);
  assert.equal(publishes, 0);
  assert.equal(items[0].dataUrl, undefined);
});
