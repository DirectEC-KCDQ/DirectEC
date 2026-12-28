// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::foz::Key;
use crate::library::Library;
use crate::manifest::Subject;
use crate::packs::{self, Cut};
use crate::profile::Profile;
use crate::recipes::Collection;
use crate::{is_plain, sha256, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const SCHEMA: u32 = 1;
const DESCRIPTION: &str = "dsd.json";
const LARGEST: u64 = 24 << 20;
const LARGEST_DESCRIPTION: u64 = 8 << 20;
const MOST_STACKS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub app: String,
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackFile {
    pub file: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confirmed {
    pub pipeline: Key,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    pub stack: String,
    pub gpu: String,
    #[serde(flatten)]
    pub profile: Profile,
    pub packs: Vec<PackFile>,
    pub confirmed: Vec<Confirmed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Description {
    pub schema: u32,
    pub game: Game,
    pub system: String,
    pub shares: Vec<Share>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Exported {
    pub pipelines: usize,
    pub confirmed: usize,
    pub bytes: u64,
}

impl Description {
    pub fn subject(&self, share: &Share) -> Subject {
        Subject {
            app: self.game.app.clone(),
            version: self.game.version.clone(),
            stack: share.stack.clone(),
        }
    }

    pub fn version_of_android(&self) -> Option<u32> {
        let number = self.system.strip_prefix("Android ")?.parse().ok()?;
        (12..100).contains(&number).then_some(number)
    }

    fn check(&self) -> Result<()> {
        let bad = |reason: &str| Err(Error::BadArchive(reason.into()));
        if self.schema != SCHEMA {
            return Err(Error::OtherVersion);
        }
        let is_app = ["steam-", "exe-"].iter().any(|kind| {
            let rest = self.game.app.strip_prefix(kind);
            rest.is_some_and(|rest| rest.bytes().all(|byte| byte.is_ascii_hexdigit()))
        });
        if !is_app {
            return bad("name of the game");
        }
        if self.shares.is_empty() || self.shares.len() > MOST_STACKS {
            return bad("nothing, or too much");
        }
        let mut stacks = HashSet::new();
        for share in &self.shares {
            self.subject(share).check()?;
            let is_named = is_plain(&share.profile.family) && is_plain(&share.profile.driver);
            if !is_named || !stacks.insert(&share.stack) {
                return bad("name of a driver");
            }
        }
        Ok(())
    }
}

pub fn export(
    library: &Library,
    driver: &str,
    game: Game,
    system: &str,
    folder: &Path,
    output: &Path,
) -> Result<Exported> {
    let mut description = Description {
        schema: SCHEMA,
        game,
        system: system.into(),
        shares: Vec::new(),
    };
    let mut files = Vec::new();
    let mut exported = Exported::default();
    let mut room = LARGEST - 1024;
    let editor = match library.editor() {
        Err(Error::Busy) => None,
        editor => Some(editor?),
    };
    for stack in library.current(&[])? {
        let Some(device) = stack.device() else {
            continue;
        };
        if let Some(editor) = &editor {
            stack.merge(editor)?;
        }
        let state = stack.state(driver);
        let mut recorded = stack.recorded_recipes()?;
        let is_good = |key: &&Key| !state.refused.contains(key) && !state.blocked.contains(key);
        let pipelines: Vec<Key> = recorded
            .pipelines()
            .iter()
            .filter(is_good)
            .copied()
            .collect();
        let place = folder.join(&stack.name);
        fs::create_dir_all(&place)?;
        for archive in stack.archives()?.into_iter().skip(1) {
            recorded.add(crate::foz::Archive::open(&archive)?);
        }
        let cuts = packs::cut(&mut recorded, &pipelines, &HashSet::new(), &place, room)?;
        room -= cuts.iter().map(|cut| cut.bytes).sum::<u64>();
        let mut shared = stack.shared_recipes()?;
        let mut confirmed = Vec::new();
        for pipeline in shared.pipelines().to_vec() {
            if state.compiled.contains(&pipeline) {
                let digest = shared.digest(pipeline)?;
                confirmed.push(Confirmed { pipeline, digest });
            }
        }
        if cuts.is_empty() && confirmed.is_empty() {
            continue;
        }
        exported.pipelines += cuts.iter().map(|cut| cut.pipelines.len()).sum::<usize>();
        exported.confirmed += confirmed.len();
        let name = |cut: &Cut| {
            let file = cut.path.file_name().unwrap_or_default();
            format!("{}/{}", stack.name, file.to_string_lossy())
        };
        description.shares.push(Share {
            stack: stack.name.clone(),
            gpu: device.gpu.clone(),
            profile: device.profile(),
            packs: cuts
                .iter()
                .map(|cut| PackFile {
                    file: name(cut),
                    sha256: cut.sha256.clone(),
                })
                .collect(),
            confirmed,
        });
        files.extend(cuts.into_iter().map(|cut| (name(&cut), cut.path)));
    }
    if description.shares.is_empty() {
        let _ = fs::remove_dir_all(folder);
        return Err(Error::NothingToShare);
    }
    description.check()?;
    let mut archive = ZipWriter::new(File::create(output)?);
    let packed = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    archive.start_file(DESCRIPTION, packed)?;
    let json = serde_json::to_vec_pretty(&description).map_err(std::io::Error::from)?;
    archive.write_all(&json)?;
    let stored = packed.compression_method(CompressionMethod::Stored);
    for (name, path) in files {
        archive.start_file(name, stored)?;
        archive.write_all(&fs::read(path)?)?;
    }
    let file = archive.finish()?;
    file.sync_data()?;
    exported.bytes = file.metadata()?.len();
    fs::remove_dir_all(folder)?;
    Ok(exported)
}

pub struct Contribution {
    pub description: Description,
    pub recipes: Vec<Collection>,
}

impl Contribution {
    pub fn open(path: &Path, folder: &Path) -> Result<Self> {
        if fs::metadata(path)?.len() > LARGEST + (1 << 20) {
            return Err(Error::TooLarge("size of a contribution"));
        }
        let mut archive = ZipArchive::new(File::open(path)?)?;
        let json = read(&mut archive, DESCRIPTION, LARGEST_DESCRIPTION)?;
        let description: Description = serde_json::from_slice(&json)
            .map_err(|error| Error::BadArchive(format!("{DESCRIPTION}: {error}")))?;
        description.check()?;
        let expected: usize = description
            .shares
            .iter()
            .map(|share| share.packs.len())
            .sum();
        if archive.len() != expected + 1 {
            return Err(Error::BadArchive("files nobody mentions".into()));
        }
        let mut recipes = Vec::new();
        for (index, share) in description.shares.iter().enumerate() {
            let place = folder.join(index.to_string());
            fs::create_dir_all(&place)?;
            let mut paths = Vec::new();
            for (number, pack) in share.packs.iter().enumerate() {
                let content = read(&mut archive, &pack.file, packs::LARGEST)?;
                if sha256(&content) != pack.sha256 {
                    return Err(Error::BadArchive(format!("{} is damaged", pack.file)));
                }
                let path = place.join(format!("{number:03}.foz"));
                fs::write(&path, content)?;
                paths.push(path);
            }
            recipes.push(packs::check(&paths)?);
        }
        Ok(Self {
            description,
            recipes,
        })
    }
}

fn read(archive: &mut ZipArchive<File>, name: &str, largest: u64) -> Result<Vec<u8>> {
    let mut content = Vec::new();
    archive
        .by_name(name)?
        .take(largest + 1)
        .read_to_end(&mut content)?;
    if content.len() as u64 > largest {
        return Err(Error::TooLarge("size of a file"));
    }
    Ok(content)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::recipes::tests::{archive, key};
    use std::path::PathBuf;

    pub(crate) fn game() -> Game {
        Game {
            app: "steam-329050".into(),
            name: "Devil May Cry 4 Special Edition".into(),
            version: "0123456789abcdef01234567".into(),
        }
    }

    pub(crate) const DEVICE: &str = "gpu=Adreno (TM) 840\nvendor=20803\ndriver_id=8\n\
                                     driver_version=2150932480\n";

    type Files = Vec<(String, Vec<u8>)>;

    pub(crate) fn contribution(
        folder: &Path,
        numbers: impl IntoIterator<Item = u32>,
        device: &str,
    ) -> PathBuf {
        let cache = folder.join("cache");
        let _ = fs::remove_dir_all(&cache);
        let stack = cache.join("shaders/dxvk-3.2.1");
        fs::create_dir_all(&stack).unwrap();
        fs::write(stack.join("device.txt"), device).unwrap();
        archive(stack.join("recorded.1.foz"), numbers);
        let output = folder.join("dsd.zip");
        let library = Library::new(&cache);
        let work = folder.join("work");
        export(&library, "one", game(), "Android 16", &work, &output).unwrap();
        output
    }

    #[test]
    fn what_is_exported_is_read_back() {
        let folder = tempfile::tempdir().unwrap();
        let path = contribution(folder.path(), [2, 1], DEVICE);
        assert!(!folder.path().join("work").exists());
        let read = Contribution::open(&path, &folder.path().join("in")).unwrap();
        let share = &read.description.shares[0];
        assert_eq!(share.profile.to_string(), "adreno-8xx/qualcomm-512.842.0");
        assert_eq!(read.description.game, game());
        assert_eq!(
            read.recipes[0].pipelines(),
            [key("7.0000000000000002"), key("7.0000000000000001")]
        );
    }

    #[test]
    fn sharing_during_a_game_leaves_its_files_alone() {
        let folder = tempfile::tempdir().unwrap();
        let stack = folder.path().join("shaders/dxvk-3.2.1");
        fs::create_dir_all(&stack).unwrap();
        fs::write(stack.join("device.txt"), DEVICE).unwrap();
        let session = archive(stack.join("recorded.1.foz"), [1, 2]);
        let library = Library::new(folder.path());
        let share = || {
            let (work, output) = (folder.path().join("work"), folder.path().join("a.zip"));
            export(&library, "driver", game(), "Android 16", &work, &output)
        };
        let editor = library.editor().unwrap();
        assert!(matches!(share(), Err(Error::NothingToShare)));
        assert!(session.exists());
        drop(editor);
        assert_eq!(share().unwrap().pipelines, 2);
        assert!(!session.exists());
    }

    #[test]
    fn only_what_the_present_translators_can_use_is_shared() {
        let folder = tempfile::tempdir().unwrap();
        let stacks = [
            ("dxvk-2.4.1", 1),
            ("dxvk-3.2.1", 3),
            ("dxvk-2.7.1", 2),
            ("vkd3d-3.2", 0),
        ];
        for (name, day) in stacks {
            let stack = folder.path().join("shaders").join(name);
            fs::create_dir_all(&stack).unwrap();
            let device = stack.join("device.txt");
            fs::write(&device, DEVICE).unwrap();
            let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(day * 86_400);
            let file = File::options().write(true).open(&device).unwrap();
            file.set_modified(time).unwrap();
            archive(stack.join("recorded.1.foz"), [day as u32 + 1]);
        }
        let output = folder.path().join("a.zip");
        let work = folder.path().join("work");
        let library = Library::new(folder.path());
        export(&library, "one", game(), "Android 16", &work, &output).unwrap();
        let read = Contribution::open(&output, &folder.path().join("in")).unwrap();
        let mut names: Vec<_> = (read.description.shares.iter())
            .map(|share| share.stack.as_str())
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["dxvk-3.2.1", "vkd3d-3.2"]);
    }

    #[test]
    fn only_a_number_is_taken_from_the_name_of_the_system() {
        let version = |system: &str| {
            let description = Description {
                schema: SCHEMA,
                game: game(),
                system: system.into(),
                shares: Vec::new(),
            };
            description.version_of_android()
        };
        assert_eq!(version("Android 16"), Some(16));
        for wrong in ["", "Android", "Android 16<script>", "Android 7000", "16"] {
            assert_eq!(version(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn what_the_driver_refused_is_not_shared_but_the_rest_is_confirmed() {
        let folder = tempfile::tempdir().unwrap();
        let cache = folder.path().join("cache");
        let library = Library::new(&cache);
        let stack = cache.join("shaders/dxvk-3.2.1");
        fs::create_dir_all(stack.join("shared")).unwrap();
        let export = || {
            let output = folder.path().join("x.zip");
            let work = folder.path().join("work");
            export(&library, "one", game(), "Android 16", &work, &output)
        };
        assert!(matches!(export(), Err(Error::NothingToShare)));
        fs::write(stack.join("device.txt"), DEVICE).unwrap();
        archive(stack.join("recorded.foz"), [1, 2]);
        archive(stack.join("shared/0000-a.foz"), [3, 4]);
        let found = library.stack("dxvk-3.2.1").unwrap();
        let mut state = found.state("one");
        state.blocked.insert(key("7.0000000000000001"));
        state.compiled.insert(key("7.0000000000000003"));
        found.save(&state).unwrap();
        let exported = export().unwrap();
        assert_eq!((exported.pipelines, exported.confirmed), (1, 1));
    }

    #[test]
    fn a_contribution_that_is_not_what_it_says_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = contribution(folder.path(), [1], DEVICE);
        let mut files = Vec::new();
        let mut archive = ZipArchive::new(File::open(&path).unwrap()).unwrap();
        for index in 0..archive.len() {
            let mut file = archive.by_index(index).unwrap();
            let mut content = Vec::new();
            file.read_to_end(&mut content).unwrap();
            files.push((file.name().unwrap().into_owned(), content));
        }
        let open = |change: &dyn Fn(&mut Files)| {
            let mut files = files.clone();
            change(&mut files);
            let mut archive = ZipWriter::new(File::create(&path).unwrap());
            for (name, content) in files {
                archive
                    .start_file(name, SimpleFileOptions::default())
                    .unwrap();
                archive.write_all(&content).unwrap();
            }
            archive.finish().unwrap();
            Contribution::open(&path, &folder.path().join("in"))
        };
        let edit = |from: &'static str, to: &'static str| {
            move |files: &mut Files| {
                let text = String::from_utf8(files[0].1.clone()).unwrap();
                assert!(text.contains(from));
                files[0].1 = text.replace(from, to).into_bytes();
            }
        };
        assert!(open(&|_| {}).is_ok());
        for change in [
            edit("steam-329050", "../../x"),
            edit("steam-329050", "other-1"),
            edit("adreno-8xx", "../x"),
            edit("dxvk-3.2.1\"", "..\""),
            edit("\"schema\": 1", "\"schema\": 9"),
        ] {
            assert!(open(&change).is_err());
        }
        assert!(open(&|files| files.push(("more".into(), Vec::new()))).is_err());
        assert!(open(&|files| files[1].1.push(0)).is_err());
        assert!(open(&|files| drop(files.remove(1))).is_err());
        assert!(open(&|files| drop(files.remove(0))).is_err());
    }
}
