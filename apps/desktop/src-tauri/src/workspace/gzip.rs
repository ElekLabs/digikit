//! The snapshot pair is stored gzip (about 3 MB for 72 MB) and expanded into the mount for the controller, which reads plain files.
use super::document::problem;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Write},
    path::Path,
};

/// Write `from` gzip-compressed to the new file `to`.
pub(super) fn compress(from: &Path, to: &Path) -> Result<(), String> {
    let run = || -> io::Result<()> {
        let mut input = BufReader::new(File::open(from)?);
        let mut out = GzEncoder::new(BufWriter::new(File::create(to)?), Compression::default());
        io::copy(&mut input, &mut out)?;
        let file = out.finish()?.into_inner().map_err(|e| e.into_error())?;
        file.sync_all()
    };
    run().map_err(problem)
}

/// Write the gzip file `from` expanded to the new file `to`.
pub(super) fn expand(from: &Path, to: &Path) -> Result<(), String> {
    let run = || -> io::Result<()> {
        let mut input = GzDecoder::new(BufReader::new(File::open(from)?));
        let mut out = BufWriter::new(File::create(to)?);
        io::copy(&mut input, &mut out)?;
        out.flush()?;
        out.into_inner().map_err(|e| e.into_error())?.sync_all()
    };
    run().map_err(problem)
}
