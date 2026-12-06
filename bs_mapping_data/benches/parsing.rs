use std::{
    fs,
    hint::black_box,
    path::{Path, PathBuf},
};

#[cfg(all(feature = "v2", feature = "info"))]
use bs_mapping_data::info_v2::InfoV2;
#[cfg(all(feature = "v4", feature = "info"))]
use bs_mapping_data::info_v4::InfoV4;
#[cfg(all(feature = "v2", feature = "beatmap"))]
use bs_mapping_data::v2::BeatmapFileV2;
#[cfg(all(feature = "v4", feature = "beatmap"))]
use bs_mapping_data::v3::BeatmapFileV3;
#[cfg(all(feature = "v4", feature = "beatmap"))]
use bs_mapping_data::v4::beatmap::BeatmapFileV4;
#[cfg(all(feature = "v4", feature = "lightshow"))]
use bs_mapping_data::v4::lightshow::LightshowFileV4;
#[cfg(feature = "beatmap")]
use bs_mapping_data::BeatmapFile;
#[cfg(feature = "info")]
use bs_mapping_data::InfoFile;
use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use pprof::criterion::{Output, PProfProfiler};
use pprof::flamegraph::color::{BackgroundColor, Color};
use pprof::flamegraph::Options;
use serde::de::DeserializeOwned;

#[derive(thiserror::Error, Debug)]
pub enum DataError {
    #[error(transparent)]
    IoError(#[from] std::io::Error),
    #[error(transparent)]
    JsonError(#[from] serde_json::Error),
}
#[cfg(all(feature = "info", feature = "v2", feature = "v3", feature = "v4"))]
pub fn try_parse_info(map_folder: &Path) -> Result<Option<InfoFile>, DataError> {
    for file in std::fs::read_dir(map_folder)? {
        let file = file?;
        if let path = file.path()
            && path.is_file()
            && path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_lowercase()
            == "info.dat"
        {
            let data = std::fs::read_to_string(path)?;
            if let Ok(v2) = serde_json::from_str::<InfoV2>(&data) {
                return Ok(Some(InfoFile::V2(v2)));
            }
            return match serde_json::from_str::<InfoV4>(&data) {
                Ok(v4) => Ok(Some(InfoFile::V4(v4))),
                Err(e) => Err(e.into()),
            };
        }
    }

    Ok(None)
}

#[cfg(all(feature = "beatmap", feature = "v2", feature = "v3", feature = "v4"))]
pub fn try_parse_beatmap(map_file: &Path) -> Result<BeatmapFile, DataError> {
    let data = std::fs::read_to_string(map_file)?;
    if let Ok(v2) = serde_json::from_str::<BeatmapFileV2>(&data) {
        return Ok(BeatmapFile::V2(v2));
    }
    if let Ok(v3) = serde_json::from_str::<BeatmapFileV3>(&data) {
        return Ok(BeatmapFile::V3(v3));
    }
    match serde_json::from_str::<BeatmapFileV4>(&data) {
        Ok(v4) => Ok(BeatmapFile::V4(v4)),
        Err(e) => Err(e.into()),
    }
}

const DEFAULT_BEATMAPS: &str = "/home/westbot/IdeaProjects/BeatCraft/fabric/run/beatmaps";

fn beatmaps_dir() -> PathBuf {
    std::env::var_os("BEATMAPS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BEATMAPS))
}

#[derive(Default)]
struct Setup {
    map_folders: Vec<PathBuf>,
    v2: Vec<PathBuf>,
    v3: Vec<PathBuf>,
    v4: Vec<PathBuf>,
    lightshows: Vec<PathBuf>,
}

#[cfg(all(feature = "beatmap", feature = "info", feature = "v2", feature = "v3", feature = "v4"))]
fn collect_setup() -> Setup {
    let mut setup = Setup::default();
    let mut beatmap_paths = Vec::new();

    let dir = fs::read_dir(beatmaps_dir()).expect("beatmaps dir not readable");
    for entry in dir.flatten() {
        let folder = entry.path();
        let Some(info) = try_parse_info(&folder).expect("failed to parse info") else {
            continue;
        };
        setup.map_folders.push(folder.clone());

        match info {
            InfoFile::V2(v2) => {
                for set in v2.difficulty_beatmap_sets {
                    for diff in set.difficulty_beatmaps {
                        beatmap_paths.push(folder.join(diff.beatmap_filename));
                    }
                }
            }
            InfoFile::V4(v4) => {
                for diff in v4.difficulty_beatmaps {
                    beatmap_paths.push(folder.join(diff.beatmap_data_filename));
                    setup
                        .lightshows
                        .push(folder.join(diff.lightshow_data_filename));
                }
            }
        }
    }

    for path in beatmap_paths {
        match try_parse_beatmap(&path).expect("beatmap parse failed") {
            BeatmapFile::V2(_) => setup.v2.push(path),
            BeatmapFile::V3(_) => setup.v3.push(path),
            BeatmapFile::V4(_) => setup.v4.push(path),
        }
    }

    eprintln!(
        "setup: {} maps, {} v2, {} v3, {} v4 beatmaps, {} lightshows",
        setup.map_folders.len(),
        setup.v2.len(),
        setup.v3.len(),
        setup.v4.len(),
        setup.lightshows.len(),
    );

    setup
}

fn load(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|p| fs::read_to_string(p).expect("read failed"))
        .collect()
}

fn total_bytes(paths: &[PathBuf]) -> u64 {
    paths
        .iter()
        .filter_map(|p| fs::metadata(p).ok())
        .map(|m| m.len())
        .sum()
}

fn bench_typed<T: DeserializeOwned>(c: &mut Criterion, name: &str, data: &[String]) {
    if data.is_empty() {
        eprintln!("skipping {name}: no files");
        return;
    }
    let mut group = c.benchmark_group(name);
    group.throughput(Throughput::Bytes(data.iter().map(|s| s.len() as u64).sum()));
    group.sample_size(20);
    group.bench_function("all", |b| {
        b.iter(|| {
            for s in data {
                black_box(serde_json::from_str::<T>(black_box(s)).unwrap());
            }
        })
    });
    group.finish();
}

fn bench_paths<R>(c: &mut Criterion, name: &str, paths: &[PathBuf], parse: impl Fn(&Path) -> R) {
    if paths.is_empty() {
        eprintln!("skipping {name}: no files");
        return;
    }
    let mut group = c.benchmark_group(name);
    group.throughput(Throughput::Bytes(total_bytes(paths)));
    group.sample_size(20);
    group.bench_function("all", |b| {
        b.iter(|| {
            for p in paths {
                black_box(parse(black_box(p)));
            }
        })
    });
    group.finish();
}

fn benches(c: &mut Criterion) {
    #[cfg(all(feature = "beatmap", feature = "info", feature = "v2", feature = "v3", feature = "v4"))]
    {
        let setup = collect_setup();

        bench_typed::<BeatmapFileV2>(c, "beatmap_v2_typed", &load(&setup.v2));
        bench_typed::<BeatmapFileV3>(c, "beatmap_v3_typed", &load(&setup.v3));
        bench_typed::<BeatmapFileV4>(c, "beatmap_v4_typed", &load(&setup.v4));
        bench_typed::<LightshowFileV4>(c, "lightshow_v4_typed", &load(&setup.lightshows));

        for (name, paths) in [
            ("beatmap_v2_via_try_parse", &setup.v2),
            ("beatmap_v3_via_try_parse", &setup.v3),
            ("beatmap_v4_via_try_parse", &setup.v4),
        ] {
            bench_paths(c, name, paths, |p| {
                try_parse_beatmap(p).expect("beatmap parse failed")
            });
        }

        bench_paths(c, "info_via_try_parse", &setup.map_folders, |p| {
            try_parse_info(p).expect("info parse failed")
        });
    }
}


criterion_group! {
    name = parsing;
    config = Criterion::default()
        .with_profiler(
        PProfProfiler::new(100, Output::Flamegraph(
            Some({
                let mut o = Options::default();
                o.bgcolors = Some(BackgroundColor::Flat(Color { r: 20, g: 20, b: 20 }));
                o
            })
        ))
    );
    targets = benches
}
criterion_main!(parsing);