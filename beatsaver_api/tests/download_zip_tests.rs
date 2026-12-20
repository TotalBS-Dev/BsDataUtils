use std::fs;
use std::path::PathBuf;
use beatsaver_api::BeatSaverAPI;
use beatsaver_api::blocking::{BlockingAPI, DownloadError};

const MAPS: &[(&str, &str)] = &[
    ("11f9c", "tenebrous"),
    ("1e6ff", "somewhere out there"),
    ("43a4a", "3 big shots from kitchen gun"),
    ("27ade", "heliov"),
];

const INVALID_MAPS: &[&str] = &[
    "invalid_id",
    "11111111111111",
];


#[test]
fn blocking_invalid_id_fails() {
    let api = BeatSaverAPI::default();

    for id in INVALID_MAPS {
        match api.download_from_id(id) {
            Err(e) => {
                println!("{:?}", e);
            }
            Ok(_) => panic!("id was actually valid"),
        }
    }
}

#[test]
fn blocking_download_and_save() -> Result<(), DownloadError> {
    let api = BeatSaverAPI::default();
    let out = PathBuf::from("./tests/test_out");

    let _ = fs::remove_dir_all(&out);
    let _ = fs::create_dir(&out);

    for (id, name) in MAPS {
        println!("Downloading {} - {}", name, id);
        let zip = api.download_from_id(id)?;
        let file = out.join(name);

        println!("Writing zip for {}", name);
        BeatSaverAPI::write_zip(zip, &file)?;
    }

    Ok(())
}

#[test]
fn blocking_download_and_extract() -> Result<(), DownloadError> {
    let api = BeatSaverAPI::default();
    let out = PathBuf::from("./tests/test_out2");

    let _ = fs::remove_dir_all(&out);
    let _ = fs::create_dir(&out);

    for (id, name) in MAPS {
        println!("Downloading {} - {}", name, id);
        let zip = api.download_from_id(id)?;
        let file = out.join(name);

        println!("Extracting zip for {} into {}", name, file.to_string_lossy());
        fs::create_dir(&file)?;
        BeatSaverAPI::extract_zip(zip, &file)?;
    }

    Ok(())
}
