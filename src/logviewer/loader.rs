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

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use std::io::Write;

    #[test]
    fn extract_file_returns_decompressed_content() -> anyhow::Result<()> {
        // Arrange
        let content = "line one\nline two\n";
        let mut encoder = GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(content.as_bytes())?;
        let gz = encoder.finish()?;

        let mut file = tempfile::NamedTempFile::new()?;
        file.write_all(&gz)?;
        file.flush()?;

        // Act
        let result = extract_file(file.path())?;

        // Assert
        assert_eq!(result, content);
        Ok(())
    }

    #[test]
    fn extract_file_errors_on_missing_file() {
        // Arrange
        let path = Path::new("/nonexistent/log.gz");

        // Act
        let result = extract_file(path);

        // Assert
        assert!(result.is_err());
    }
}
