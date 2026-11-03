use openrecover_core::{OpenRecoverError, Result};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

pub const DEFAULT_CHUNK_SIZE: usize = 4 * 1024 * 1024;
pub const MAX_READ_SIZE: usize = 64 * 1024 * 1024;
#[derive(Debug, Clone)]
pub struct ImageInfo {
    pub path: PathBuf,
    pub size: u64,
}
pub struct StorageImage {
    file: File,
    info: ImageInfo,
}
impl StorageImage {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let file = File::open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(OpenRecoverError::InvalidInput(
                "source is not a regular file".into(),
            ));
        }
        Ok(Self {
            file,
            info: ImageInfo {
                path: path.to_path_buf(),
                size: metadata.len(),
            },
        })
    }
    pub fn info(&self) -> &ImageInfo {
        &self.info
    }
    pub fn read_at(&mut self, offset: u64, length: usize) -> Result<Vec<u8>> {
        if length > MAX_READ_SIZE {
            return Err(OpenRecoverError::InvalidInput(
                "bounded read exceeds 64 MiB".into(),
            ));
        }
        if offset > self.info.size {
            return Err(OpenRecoverError::InvalidInput(
                "offset exceeds image size".into(),
            ));
        }
        let available = (self.info.size - offset).min(length as u64) as usize;
        let mut data = vec![0; available];
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(&mut data)?;
        Ok(data)
    }
    pub fn chunks(&mut self, chunk_size: usize, overlap: usize) -> Result<ChunkIter<'_>> {
        if chunk_size == 0 || chunk_size > MAX_READ_SIZE || overlap >= chunk_size {
            return Err(OpenRecoverError::InvalidInput(
                "invalid chunk size or overlap".into(),
            ));
        }
        Ok(ChunkIter {
            image: self,
            chunk_size,
            overlap,
            offset: 0,
            done: false,
        })
    }
}
pub struct Chunk {
    pub offset: u64,
    pub data: Vec<u8>,
}
pub struct ChunkIter<'a> {
    image: &'a mut StorageImage,
    chunk_size: usize,
    overlap: usize,
    offset: u64,
    done: bool,
}
impl Iterator for ChunkIter<'_> {
    type Item = Result<Chunk>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.done || self.offset >= self.image.info.size {
            return None;
        }
        let current = self.offset;
        match self.image.read_at(current, self.chunk_size) {
            Ok(data) => {
                if data.len() < self.chunk_size {
                    self.done = true
                } else {
                    self.offset += (self.chunk_size - self.overlap) as u64
                }
                Some(Ok(Chunk {
                    offset: current,
                    data,
                }))
            }
            Err(e) => {
                self.done = true;
                Some(Err(e))
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn bounded_reads_and_offsets() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(b"0123456789").unwrap();
        let mut i = StorageImage::open(f.path()).unwrap();
        assert_eq!(i.read_at(8, 8).unwrap(), b"89");
        assert!(i.read_at(11, 1).is_err());
    }
}
