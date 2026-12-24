use super::MemoryStore;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use tempfile::NamedTempFile;

const HEADER: &[u8; 5] = b"QFDB\x01";
const MAX_ROWS: usize = 100_000;
const MAX_FIELD: usize = 16 * 1024 * 1024;
const MAX_PAYLOAD: usize = 64 * 1024 * 1024;

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

fn charge(size: usize, remaining: &mut usize) -> io::Result<()> {
    if size > MAX_FIELD || size > *remaining {
        return Err(invalid("snapshot payload limit exceeded"));
    }
    *remaining -= size;
    Ok(())
}

fn number(input: &mut impl Read) -> io::Result<usize> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes) as usize)
}

fn field(input: &mut impl Read, remaining: &mut usize) -> io::Result<Vec<u8>> {
    let size = number(input)?;
    charge(size, remaining)?;
    let mut bytes = vec![0; size];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

impl MemoryStore {
    /// Write a complete snapshot and replace the destination only after syncing.
    pub fn save(&self, path: impl AsRef<Path>) -> io::Result<()> {
        let path = path.as_ref();
        let parent = path.parent().unwrap_or(Path::new("."));
        let count = self.entries.len();
        if count > MAX_ROWS {
            return Err(invalid("too many records"));
        }
        let mut temp = NamedTempFile::new_in(parent)?;
        let mut remaining = MAX_PAYLOAD;
        {
            let mut out = BufWriter::new(temp.as_file_mut());
            out.write_all(HEADER)?;
            out.write_all(&(count as u32).to_le_bytes())?;
            for (key, value) in self.scan() {
                for bytes in [key, value] {
                    charge(bytes.len(), &mut remaining)?;
                    out.write_all(&(bytes.len() as u32).to_le_bytes())?;
                    out.write_all(bytes)?;
                }
            }
            out.flush()?;
        }
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    /// Validate the entire snapshot before replacing any live entries.
    pub fn load(&mut self, path: impl AsRef<Path>) -> io::Result<()> {
        let mut input = BufReader::new(File::open(path)?);
        let mut header = [0; 5];
        input.read_exact(&mut header)?;
        if &header != HEADER {
            return Err(invalid("unknown snapshot format or version"));
        }
        let count = number(&mut input)?;
        if count > MAX_ROWS {
            return Err(invalid("too many records"));
        }
        let mut next = Self::default();
        let mut remaining = MAX_PAYLOAD;
        for _ in 0..count {
            let key = field(&mut input, &mut remaining)?;
            let value = field(&mut input, &mut remaining)?;
            if next.entries.insert(key, value).is_some() {
                return Err(invalid("duplicate key"));
            }
        }
        if input.read(&mut [0])? != 0 {
            return Err(invalid("trailing bytes"));
        }
        *self = next;
        Ok(())
    }
}
