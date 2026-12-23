// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Cuts recipes in small archives, in the order they are used in the game.
//!
//! A pack only needs those before it: any number of them can be downloaded and compiled,
//! starting with the first minutes of the game.

use crate::foz::{Archive, Key, Kind, Writer};
use crate::recipes::{read, Collection};
use crate::{sha256, Error, Result};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Wanted size of a pack: about one scene, so that little is downloaded again when one grows.
pub const SIZE: u64 = 512 << 10;
/// A single pipeline may be larger than a pack.
pub const LARGEST: u64 = 8 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    pub path: PathBuf,
    pub sha256: String,
    pub bytes: u64,
    pub pipelines: Vec<Key>,
}

/// Writes `pipelines` to `<folder>/<number>.foz`, with all they need that is not in
/// `known`, until `room` bytes are used. Damaged or incomplete ones are left out.
pub fn cut(
    collection: &mut Collection,
    pipelines: &[Key],
    known: &HashSet<Key>,
    folder: &Path,
    room: u64,
) -> Result<Vec<Cut>> {
    let applications = collection.applications();
    let mut known = known.clone();
    let mut cuts = Vec::new();
    let mut used = 0;
    let mut current: Option<(PathBuf, Writer, Vec<Key>)> = None;
    for &pipeline in pipelines {
        let Ok(mut keys) = collection.closure(pipeline) else {
            continue;
        };
        if let Some((application, link)) = applications.get(&pipeline) {
            keys.extend([*application, *link]);
        }
        keys.retain(|key| !known.contains(key));
        let length = collection.length(&keys);
        if length > LARGEST - 1024 {
            continue;
        }
        if used + length > room {
            break;
        }
        let is_full = |(_, writer, _): &(_, Writer, _)| writer.length() + length > SIZE;
        if let Some(full) = current.take_if(|current| is_full(current)) {
            cuts.push(finish(full)?);
        }
        let (_, writer, written) = match &mut current {
            Some(current) => current,
            None => {
                let path = folder.join(format!("{:03}.foz", cuts.len()));
                let writer = Writer::create(&path)?;
                current.insert((path, writer, Vec::new()))
            }
        };
        collection.copy(&keys, writer)?;
        written.push(pipeline);
        used += length;
        known.extend(keys);
    }
    if let Some(last) = current {
        cuts.push(finish(last)?);
    }
    Ok(cuts)
}

fn finish((path, writer, pipelines): (PathBuf, Writer, Vec<Key>)) -> Result<Cut> {
    let bytes = writer.finish()?;
    let sha256 = sha256(&fs::read(&path)?);
    Ok(Cut {
        path,
        sha256,
        bytes,
        pipelines,
    })
}

/// Reads every recipe of packs that come from someone else. Each pack must be complete
/// with those before it, and hold nothing that no pipeline needs.
pub fn check(paths: &[PathBuf]) -> Result<Collection> {
    let mut collection = Collection::default();
    let mut used = HashSet::new();
    for path in paths {
        if fs::metadata(path)?.len() > LARGEST {
            return Err(Error::TooLarge("size of a pack"));
        }
        let mut archive = Archive::open(path)?;
        let entries = archive.entries().to_vec();
        for entry in &entries {
            read(entry.key, &archive.content(entry)?)?;
        }
        collection.add(archive);
        for entry in entries.iter().filter(|entry| entry.key.kind.is_pipeline()) {
            used.extend(collection.closure(entry.key)?);
        }
    }
    let applications = collection.applications();
    for (application, link) in applications.values() {
        used.extend([*application, *link]);
        collection.content(*application)?;
    }
    let is_useless = |key: &Key| !used.contains(key) && key.kind != Kind::Link;
    let useless = collection.keys().find(is_useless);
    match useless {
        Some(key) => Err(Error::Damaged(format!("{key} is not needed"))),
        None => Ok(collection),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipes::tests::{archive, key, shader_recipe};

    #[test]
    fn packs_are_complete_with_those_before_them() {
        let folder = tempfile::tempdir().unwrap();
        let source = archive(folder.path().join("a.foz"), 1..=9);
        let mut collection = Collection::open([source]).unwrap();
        let pipelines = collection.pipelines().to_vec();
        let nothing = HashSet::new();
        let cuts = cut(&mut collection, &pipelines, &nothing, folder.path(), SIZE).unwrap();
        assert_eq!(cuts.len(), 1);
        assert_eq!(cuts[0].pipelines, pipelines);
        assert_eq!(cuts[0].bytes, fs::metadata(&cuts[0].path).unwrap().len());
        let mut checked = check(&[cuts[0].path.clone()]).unwrap();
        assert_eq!(checked.pipelines(), pipelines);
        assert_eq!(checked.applications().len(), 9);

        // The end is left out rather than going over the limit.
        let room = cuts[0].bytes / 2;
        let some = cut(&mut collection, &pipelines, &nothing, folder.path(), room).unwrap();
        assert_eq!(some[0].pipelines, pipelines[..some[0].pipelines.len()]);
        assert!(some[0].bytes <= room + 16 && some[0].pipelines.len() > 2);

        // What is known is not written again.
        let known: HashSet<Key> = checked.keys().collect();
        let source = archive(folder.path().join("b.foz"), 1..=10);
        let mut more = Collection::open([source]).unwrap();
        let pipelines = more.pipelines().to_vec();
        let first = folder.path().join("first.foz");
        fs::rename(&some[0].path, &first).unwrap();
        let known_only: HashSet<Key> = check(std::slice::from_ref(&first))
            .unwrap()
            .keys()
            .collect();
        assert!(known.len() > known_only.len());
        let rest: Vec<Key> = pipelines
            .into_iter()
            .filter(|pipeline| !known_only.contains(pipeline))
            .collect();
        let cuts = cut(&mut more, &rest, &known_only, folder.path(), SIZE).unwrap();
        assert!(check(&[cuts[0].path.clone()]).is_err());
        let all = check(&[first, cuts[0].path.clone()]).unwrap();
        assert_eq!(all.pipelines().len(), 10);
    }

    #[test]
    fn packs_with_something_hidden_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = archive(folder.path().join("a.foz"), [1]);
        assert!(check(std::slice::from_ref(&path)).is_ok());
        let mut writer = Writer::append(&path).unwrap();
        let (shader, content) = shader_recipe(77);
        writer.add(shader, &content).unwrap();
        writer.finish().unwrap();
        assert!(matches!(check(&[path]), Err(Error::Damaged(_))));
        assert_eq!(shader, key("4.000000000000504d"));
    }
}
