#[cfg(feature = "blocking")]
pub mod blocking;
#[cfg(feature = "async")]
pub mod r#async;

use std::borrow::Cow;
use std::fmt::Formatter;
use std::io::Cursor;
use std::path::Path;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde::de::{Error, Visitor};
use schema_gen::prelude::*;

swagger! {
    schema = "src/beatsaver.schema.json",

    overrides {
        format "date-time" = chrono::DateTime<chrono::Utc>,

        Short = i16,
        Float = f32,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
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


impl Serialize for BeatSaverAPI {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.endpoint.get_endpoint())
    }
}

struct APIStringVisitor;

impl<'de> Deserialize<'de> for BeatSaverAPI {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Self { endpoint: RequestEndpoint { endpoint: deserializer.deserialize_string(APIStringVisitor)? }})
    }
}

impl<'de> Visitor<'de> for APIStringVisitor {
    type Value = Cow<'static, str>;
    fn expecting(&self, formatter: &mut Formatter) -> std::fmt::Result {
        write!(formatter, "a url string")
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(if v == "https://api.beatsaver.com" {
            Cow::Borrowed("https://api.beatsaver.com")
        } else {
            Cow::Owned(v.to_string())
        })
    }

    fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(if v == "https://api.beatsaver.com" {
            Cow::Borrowed("https://api.beatsaver.com")
        } else {
            Cow::Owned(v)
        })
    }
}


