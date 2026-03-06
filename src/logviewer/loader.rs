use anyhow::Context;
use flate2::read::GzDecoder;
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub fn extract_file(path: &Path) -> anyhow::Result<String> {
    let mut content = String::new();
    GzDecoder::new(File::open(path).context("Failed to open gzip file")?)
        .read_to_string(&mut content)
        .context("Failed to decompress file")?;
    Ok(content)
}
