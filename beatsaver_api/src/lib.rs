pub mod blocking;
pub mod r#async;

use std::borrow::Cow;
use std::io::Cursor;
use std::path::Path;
use schema_gen::prelude::*;

swagger! {
    schema = "src/beatsaver.schema.json",

    overrides {
        format "date-time" = chrono::DateTime<chrono::Utc>,

        Short = i16,
        Float = f32,
    }
}

pub struct BeatSaverAPI {
    endpoint: RequestEndpoint,
}

#[derive(thiserror::Error, Debug)]
pub enum WriteError {
    #[error(transparent)]
    IoError(#[from] std::io::Error),
    #[error(transparent)]
    ZipError(#[from] zip::result::ZipError),
}

impl BeatSaverAPI {
    pub fn from_custom_endpoint(url: impl Into<Cow<'static, str>>) -> Self {
        Self {
            endpoint: RequestEndpoint::new(url),
        }
    }

    /// Writes in-memory zip data to disk, after validating that the data is valid zip data.
    pub fn write_zip(contents: Vec<u8>, path: &Path) -> Result<(), WriteError> {
        let reader = Cursor::new(contents.as_slice());
        // validate that the data is valid zip file data.
        let _archive = zip::ZipArchive::new(reader)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    /// Extracts the zip data into the given folder path.
    /// The given path must already exist and must be a folder.
    pub fn extract_zip(contents: Vec<u8>, path: &Path) -> Result<(), WriteError> {
        let reader = Cursor::new(contents);
        let mut archive = zip::ZipArchive::new(reader)?;
        archive.extract(path)?;
        Ok(())
    }

}

impl Default for BeatSaverAPI {
    fn default() -> Self {
        Self::from_custom_endpoint("https://api.beatsaver.com")
    }
}



