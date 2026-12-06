use std::{fs, path::PathBuf};

use serde_json::Value;
#[cfg(all(feature = "v3", feature = "tracks"))]
use crate::animation_v3::{
    AnimateComponentDataV3, AnimateTrackDataV3, AssignPathAnimationDataV3,
    AssignPlayerToTrackDataV3, AssignTrackParentDataV3, CustomEventDataV3,
};
#[cfg(all(feature = "v2", feature = "beatmap"))]
use crate::v2::BeatmapFileV2;
#[cfg(feature = "beatmap")]
use crate::v3::BeatmapFileV3;
#[cfg(feature = "info")]
use crate::InfoFile;
#[cfg(all(feature = "info", feature = "v2", feature = "v4"))]
use crate::tests::try_parse_info;

const DEFAULT_BEATMAPS: &str = "/home/westbot/IdeaProjects/BeatCraft/fabric/run/beatmaps";

const KNOWN_V3: &[&str] = &[
    "AnimateTrack",
    "AssignPathAnimation",
    "AssignTrackParent",
    "AssignPlayerToTrack",
    "AnimateComponent",
];

fn beatmaps_dir() -> PathBuf {
    std::env::var_os("BEATMAPS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BEATMAPS))
}

/// If this Unknown payload has a `t` matching a known event type, return it.
fn known_type_of(v: &Value) -> Option<&str> {
    v.as_object()?
        .get("t")?
        .as_str()
        .filter(|t| KNOWN_V3.contains(t))
}

#[cfg(all(feature = "v3", feature = "tracks"))]
/// Re-parses `d` with the typed struct to find out why it fell back.
fn diagnose(t: &str, v: &Value) -> String {
    let Some(d) = v.as_object().and_then(|o| o.get("d")) else {
        return format!("type '{t}' has no `d`");
    };
    let d = d.clone();
    let err = match t {
        "AnimateTrack" => serde_json::from_value::<AnimateTrackDataV3>(d).err(),
        "AssignPathAnimation" => serde_json::from_value::<AssignPathAnimationDataV3>(d).err(),
        "AssignTrackParent" => serde_json::from_value::<AssignTrackParentDataV3>(d).err(),
        "AssignPlayerToTrack" => serde_json::from_value::<AssignPlayerToTrackDataV3>(d).err(),
        "AnimateComponent" => serde_json::from_value::<AnimateComponentDataV3>(d).err(),
        _ => unreachable!("filtered by known_type_of"),
    };
    match err {
        Some(e) => format!("typed parse failed: {e}"),
        None => "parses fine on its own (tag/flatten quirk?)".into(),
    }
}

fn truncated(v: &Value, max: usize) -> String {
    let s = v.to_string();
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}... ({} bytes total)", &s[..end], s.len())
}

#[cfg(all(feature = "info", feature = "beatmap"))]
#[test]
fn print_malformed_v3_custom_events() -> Result<(), Box<dyn std::error::Error>> {
    let (mut v3_files, mut failed_files) = (0usize, 0usize);
    let (mut total, mut malformed, mut truly_unknown) = (0usize, 0usize, 0usize);

    for entry in fs::read_dir(beatmaps_dir())?.flatten() {
        let folder = entry.path();
        let Some(InfoFile::V2(info)) = try_parse_info(&folder)? else {
            continue;
        };

        for set in info.difficulty_beatmap_sets {
            for diff in set.difficulty_beatmaps {
                let path = folder.join(&diff.beatmap_filename);
                let data = fs::read_to_string(&path)?;

                if serde_json::from_str::<BeatmapFileV2>(&data).is_ok() {
                    continue;
                }
                let map = match serde_json::from_str::<BeatmapFileV3>(&data) {
                    Ok(m) => m,
                    Err(e) => {
                        failed_files += 1;
                        println!("NOT PARSEABLE AS V3: {}\n  {e}\n", path.display());
                        continue;
                    }
                };
                v3_files += 1;

                let Some(custom) = map.custom_data else { continue };
                for (i, ev) in custom.custom_events.iter().enumerate() {
                    total += 1;
                    let CustomEventDataV3::Unknown(v) = &ev.event else {
                        continue;
                    };
                    let Some(t) = known_type_of(v) else {
                        truly_unknown += 1;
                        continue;
                    };
                    malformed += 1;
                    println!(
                        "MALFORMED '{t}' event #{i} in {}\n  beat: {:?}\n  reason: {}\n  data: {}\n",
                        path.display(),
                        ev.beat,
                        diagnose(t, v),
                        truncated(v, 400),
                    );
                }
            }
        }
    }

    println!(
        "summary: {v3_files} v3 maps ({failed_files} failed to parse), {total} custom events, \
         {malformed} malformed known-type, {truly_unknown} truly unknown (not printed)"
    );
    Ok(())
}