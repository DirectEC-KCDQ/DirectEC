// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The shared library, as the workflow of the repository keeps it.
//!
//! A pipeline is only published for a profile once enough different players sent the same
//! one, to the last byte, from phones of this profile. Until then, nothing of it is kept
//! but its name and who sent it: the repository never hosts what a single person sent.
//!
//! For each game: `<version>/<stack>.json`, the signed manifest, `packs/<sha256>.foz`, and
//! `votes/<version>/<stack>.json`.

use crate::contribution::Contribution;
use crate::foz::Key;
use crate::manifest::{Manifest, Offer, Pack, Subject};
use crate::packs::{self, Cut};
use crate::profile::Profile;
use crate::recipes::Collection;
use crate::{hex, Error, Result};
use ed25519_dalek::{SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Different players needed.
pub const QUORUM: usize = 3;
/// The last pack is completed until it has this size.
const FULL: u64 = packs::SIZE / 2;
/// Of the packs of a profile.
const LARGEST_OFFER: u64 = 256 << 20;
/// Different contents under the same name: only damage or malice makes several.
const MOST_VARIANTS: usize = 8;

/// Who sent each content of each pipeline.
type Votes = BTreeMap<Key, BTreeMap<String, BTreeSet<String>>>;

#[derive(Default, Serialize, Deserialize)]
struct Ballot {
    /// By `<family>/<driver>`.
    profiles: BTreeMap<String, Votes>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Pipelines this player sent or confirmed, not published yet for their profile.
    pub counted: usize,
    /// Those that had been published before.
    pub known: usize,
    /// Those this contribution made available.
    pub published: usize,
}

pub struct Pool {
    root: PathBuf,
    key: SigningKey,
    /// Those it reads.
    trusted: Vec<VerifyingKey>,
}

fn read_or_default<T: Default>(
    path: &Path,
    parse: impl FnOnce(&str) -> Result<T>,
) -> Result<Option<T>> {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn write(path: &Path, content: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, content)?;
    Ok(())
}

impl Pool {
    pub fn new(root: &Path, key: SigningKey) -> Self {
        Self {
            root: root.into(),
            trusted: vec![key.verifying_key()],
            key,
        }
    }

    /// Nobody can tell who voted, nor that the same person voted for two games.
    fn voter(&self, app: &str, contributor: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.key.to_bytes());
        hasher.update(format!("voter\0{app}\0{contributor}"));
        hex(&hasher.finalize()[..8])
    }

    fn manifest(&self, subject: &Subject) -> Result<Manifest> {
        let path = self.root.join(subject.path());
        match fs::read_to_string(path) {
            Ok(text) => Manifest::open(&text, &self.trusted, subject),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Ok(Manifest::new(subject.clone()))
            }
            Err(error) => Err(error.into()),
        }
    }

    fn recipes(&self, subject: &Subject, packs: &[Pack]) -> Result<Collection> {
        Collection::open(packs.iter().map(|pack| self.root.join(pack.path(subject))))
    }

    /// Counts the votes of `contributor`, and publishes what has enough of them.
    pub fn add(
        &self,
        contribution: &mut Contribution,
        contributor: &str,
        folder: &Path,
    ) -> Result<Report> {
        let mut report = Report::default();
        let description = &contribution.description;
        let voter = self.voter(&description.game.app, contributor);
        let system = description.version_of_android();
        for (share, recipes) in description.shares.iter().zip(&mut contribution.recipes) {
            let subject = description.subject(share);
            subject.check()?;
            let mut manifest = self.manifest(&subject)?;
            let path = self.root.join(format!("{}/votes", subject.app));
            let path = path.join(format!("{}/{}.json", subject.version, subject.stack));
            let bad = |error: serde_json::Error| Error::BadManifest(error.to_string());
            let mut ballot = read_or_default(&path, |text| {
                serde_json::from_str::<Ballot>(text).map_err(bad)
            })?
            .unwrap_or_default();
            let votes = ballot
                .profiles
                .entry(share.profile.to_string())
                .or_default();

            let offer = manifest
                .offers
                .iter()
                .find(|offer| offer.profile == share.profile);
            let offered = match offer {
                Some(offer) => self.recipes(&subject, &offer.packs)?,
                None => Collection::default(),
            };
            let offered: HashSet<Key> = offered.pipelines().iter().copied().collect();
            let mut vote = |pipeline: Key, digest: String| {
                if offered.contains(&pipeline) {
                    report.known += 1;
                    return false;
                }
                let variants = votes.entry(pipeline).or_default();
                if variants.len() >= MOST_VARIANTS && !variants.contains_key(&digest) {
                    return false;
                }
                report.counted += 1;
                let voters = variants.entry(digest).or_default();
                voters.insert(voter.clone());
                voters.len() >= QUORUM
            };

            let mut ready = Vec::new();
            for pipeline in recipes.pipelines().to_vec() {
                let digest = recipes.digest(pipeline)?;
                if vote(pipeline, digest) {
                    ready.push(pipeline);
                }
            }
            let origin = (&share.profile, system);
            let mut published =
                self.publish(&subject, &mut manifest, origin, recipes, &ready, folder)?;

            // Phones of a profile may confirm what those of another one sent.
            let everything = manifest.offers.iter().flat_map(|offer| offer.packs.clone());
            let mut everything = self.recipes(&subject, &everything.collect::<Vec<_>>())?;
            let known: HashSet<Key> = everything.pipelines().iter().copied().collect();
            let mut ready = Vec::new();
            for confirmed in &share.confirmed {
                let pipeline = confirmed.pipeline;
                let is_right = known.contains(&pipeline)
                    && !published.contains(&pipeline)
                    && everything.digest(pipeline)? == confirmed.digest;
                if is_right && vote(pipeline, confirmed.digest.clone()) {
                    ready.push(pipeline);
                }
            }
            let more = self.publish(
                &subject,
                &mut manifest,
                origin,
                &mut everything,
                &ready,
                folder,
            )?;
            published.extend(more);

            report.published += published.len();
            for pipeline in &published {
                votes.remove(pipeline);
            }
            let json = serde_json::to_vec(&ballot).map_err(io::Error::from)?;
            write(&path, &json)?;
            if !published.is_empty() {
                self.sign(&mut manifest)?;
            }
        }
        self.clean(&description.game.app)?;
        Ok(report)
    }

    fn sign(&self, manifest: &mut Manifest) -> Result<()> {
        manifest.revision += 1;
        let signed = manifest.sign(&self.key)?;
        write(&self.root.join(manifest.subject.path()), signed.as_bytes())
    }

    /// Signs again what `old` signed, after a change of key. Votes start again: the names
    /// of the voters came from the old key. Returns the number of manifests.
    pub fn renew(&mut self, old: VerifyingKey) -> Result<usize> {
        self.trusted = vec![old];
        let mut manifests = Vec::new();
        for app in self.apps()? {
            manifests.extend(self.manifests(&app)?);
            let votes = self.root.join(&app).join("votes");
            if votes.exists() {
                fs::remove_dir_all(votes)?;
            }
        }
        self.trusted = vec![self.key.verifying_key()];
        for manifest in &mut manifests {
            self.sign(manifest)?;
        }
        Ok(manifests.len())
    }

    /// Adds `pipelines` to the offer of `profile`. Returns those that are now in it.
    fn publish(
        &self,
        subject: &Subject,
        manifest: &mut Manifest,
        (profile, system): (&Profile, Option<u32>),
        source: &mut Collection,
        pipelines: &[Key],
        folder: &Path,
    ) -> Result<HashSet<Key>> {
        if pipelines.is_empty() {
            return Ok(HashSet::new());
        }
        let position = manifest
            .offers
            .iter()
            .position(|offer| offer.profile == *profile);
        let mut kept = position.map_or_else(Vec::new, |index| manifest.offers[index].packs.clone());
        // Rather than one more small file, the last one grows.
        let is_small = kept.last().is_some_and(|pack| pack.bytes < FULL);
        let completed: Vec<Pack> = if is_small { kept.pop() } else { None }
            .into_iter()
            .collect();
        let used: u64 = kept.iter().map(|pack| pack.bytes).sum();
        let folder = folder.join("cut");
        fs::create_dir_all(&folder)?;

        let mut known: HashSet<Key> = self.recipes(subject, &kept)?.keys().collect();
        // One after the other: each source has its own content for a name.
        let mut previous = self.recipes(subject, &completed)?;
        let joined = folder.join("joined.foz");
        let mut writer = crate::foz::Writer::create(&joined)?;
        let mut order = Vec::new();
        for (collection, wanted) in [(&mut previous, None), (&mut *source, Some(pipelines))] {
            let wanted = wanted.map_or_else(|| collection.pipelines().to_vec(), <[Key]>::to_vec);
            let applications = collection.applications();
            for pipeline in wanted {
                let mut keys = collection.closure(pipeline)?;
                if let Some((application, link)) = applications.get(&pipeline) {
                    keys.extend([*application, *link]);
                }
                keys.retain(|key| !known.contains(key));
                collection.copy(&keys, &mut writer)?;
                order.push(pipeline);
            }
        }
        writer.finish()?;
        // What the kept packs have is needed to follow the pipelines.
        let mut paths: Vec<PathBuf> = kept
            .iter()
            .map(|pack| self.root.join(pack.path(subject)))
            .collect();
        paths.push(joined);
        let mut joined = Collection::open(paths)?;
        // A name may already stand for another content, sent by someone else.
        let mut expected = HashMap::new();
        for &pipeline in pipelines {
            expected.insert(pipeline, source.digest(pipeline)?);
        }
        let mut right = Vec::new();
        for pipeline in order {
            let digest = joined.digest(pipeline)?;
            if expected
                .get(&pipeline)
                .is_none_or(|expected| *expected == digest)
            {
                right.push(pipeline);
            }
        }
        let cuts = packs::cut(&mut joined, &right, &known, &folder, LARGEST_OFFER - used)?;
        known.clear();
        let mut count = kept.last().map_or(0, |pack| pack.pipelines);
        let mut published = HashSet::new();
        for cut in cuts {
            count += cut.pipelines.len() as u32;
            let Cut {
                path,
                sha256,
                bytes,
                pipelines,
            } = cut;
            let pack = Pack {
                sha256,
                bytes,
                pipelines: count,
            };
            write(&self.root.join(pack.path(subject)), &fs::read(path)?)?;
            kept.push(pack);
            published.extend(pipelines);
        }
        published.retain(|pipeline| expected.contains_key(pipeline));
        let mut systems = position.map_or_else(BTreeSet::new, |index| {
            manifest.offers[index].systems.clone()
        });
        systems.extend(system);
        let offer = Offer {
            profile: profile.clone(),
            systems,
            packs: kept,
        };
        match position {
            Some(index) => manifest.offers[index] = offer,
            None => manifest.offers.push(offer),
        }
        fs::remove_dir_all(&folder)?;
        Ok(published)
    }

    /// Every manifest of a game, checked.
    fn manifests(&self, app: &str) -> Result<Vec<Manifest>> {
        let mut manifests = Vec::new();
        for version in entries(&self.root.join(app))? {
            let name = |path: &Path| {
                path.file_stem()
                    .map(|name| name.to_string_lossy().into_owned())
            };
            let is_version = !version.ends_with("packs") && !version.ends_with("votes");
            for path in is_version
                .then(|| entries(&version))
                .transpose()?
                .into_iter()
                .flatten()
            {
                let subject = Subject {
                    app: app.into(),
                    version: version
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into(),
                    stack: name(&path).unwrap_or_default(),
                };
                manifests.push(self.manifest(&subject)?);
            }
        }
        Ok(manifests)
    }

    /// Deletes the packs that were replaced.
    fn clean(&self, app: &str) -> Result<()> {
        let mut used = HashSet::new();
        for manifest in self.manifests(app)? {
            for pack in manifest.offers.iter().flat_map(|offer| &offer.packs) {
                used.insert(self.root.join(pack.path(&manifest.subject)));
            }
        }
        for path in entries(&self.root.join(app).join("packs"))? {
            if !used.contains(&path) {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    fn apps(&self) -> Result<Vec<String>> {
        let folders = entries(&self.root)?
            .into_iter()
            .filter(|path| path.is_dir());
        let names = folders.filter_map(|path| Some(path.file_name()?.to_string_lossy().into()));
        Ok(names.collect())
    }

    /// Checks everything that is published. Returns the number of manifests and of packs.
    pub fn verify(&self) -> Result<(usize, usize)> {
        let (mut count, mut packs) = (0, 0);
        for app in self.apps()? {
            for manifest in self.manifests(&app)? {
                count += 1;
                for offer in &manifest.offers {
                    let mut paths = Vec::new();
                    for pack in &offer.packs {
                        let path = self.root.join(pack.path(&manifest.subject));
                        if crate::sha256(&fs::read(&path)?) != pack.sha256 {
                            return Err(Error::Damaged(path.display().to_string()));
                        }
                        paths.push(path);
                    }
                    packs::check(&paths)?;
                    packs += paths.len();
                }
            }
        }
        Ok((count, packs))
    }
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>> {
    match fs::read_dir(folder) {
        Ok(entries) => Ok(entries
            .map(|entry| Ok(entry?.path()))
            .filter(|path: &io::Result<PathBuf>| {
                let name = path.as_ref().ok().and_then(|path| path.file_name());
                !name.is_some_and(|name| name.to_string_lossy().starts_with('.'))
            })
            .collect::<io::Result<_>>()?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contribution::tests::{contribution, game, DEVICE};
    use crate::contribution::Confirmed;
    use crate::recipes::tests::key;

    struct Bench {
        folder: tempfile::TempDir,
        pool: Pool,
    }

    const OTHER: &str = "gpu=Mali-G720\nvendor=5045\ndriver_id=9\ndriver_version=1\n";

    impl Bench {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            let pool = Pool::new(
                &folder.path().join("pool"),
                SigningKey::from_bytes(&[3; 32]),
            );
            Self { folder, pool }
        }

        fn read(&self, numbers: &[u32], device: &str) -> Contribution {
            let folder = self.folder.path();
            let path = contribution(folder, numbers.iter().copied(), device);
            let place = folder.join("in");
            let _ = fs::remove_dir_all(&place);
            Contribution::open(&path, &place).unwrap()
        }

        fn add(&self, mut contribution: Contribution, who: &str) -> (usize, usize, usize) {
            let folder = self.folder.path().join("temporary");
            let report = self.pool.add(&mut contribution, who, &folder).unwrap();
            self.pool.verify().unwrap();
            (report.counted, report.known, report.published)
        }

        fn manifest(&self) -> Manifest {
            let game = game();
            let subject = Subject {
                app: game.app,
                version: game.version,
                stack: "dxvk-3.2.1".into(),
            };
            self.pool.manifest(&subject).unwrap()
        }
    }

    #[test]
    fn a_pipeline_is_published_once_three_players_sent_it() {
        let bench = Bench::new();
        assert_eq!(bench.add(bench.read(&[1, 2], DEVICE), "ann"), (2, 0, 0));
        // The same person again, or someone with another phone.
        assert_eq!(bench.add(bench.read(&[1, 2], DEVICE), "ann"), (2, 0, 0));
        assert_eq!(bench.add(bench.read(&[1, 2], OTHER), "bob"), (2, 0, 0));
        assert_eq!(bench.add(bench.read(&[1], DEVICE), "bob"), (1, 0, 0));
        assert!(bench.manifest().offers.is_empty());
        assert_eq!(bench.pool.verify().unwrap(), (0, 0));

        assert_eq!(bench.add(bench.read(&[1, 2], DEVICE), "cat"), (2, 0, 1));
        assert_eq!(bench.add(bench.read(&[1, 2], DEVICE), "dan"), (1, 1, 1));
        let manifest = bench.manifest();
        assert_eq!(manifest.offers.len(), 1);
        // The small pack was completed, and the first one is gone.
        let offer = &manifest.offers[0];
        assert_eq!(offer.packs.len(), 1);
        assert_eq!(offer.packs[0].pipelines, 2);
        assert_eq!(bench.pool.verify().unwrap(), (1, 1));
        let packs = bench.folder.path().join("pool/steam-329050/packs");
        assert_eq!(entries(&packs).unwrap().len(), 1);
    }

    #[test]
    fn players_with_another_phone_confirm_what_was_published() {
        let bench = Bench::new();
        for who in ["ann", "bob", "cat"] {
            bench.add(bench.read(&[1], DEVICE), who);
        }
        let mut published = bench
            .pool
            .recipes(&bench.manifest().subject, &bench.manifest().offers[0].packs)
            .unwrap();
        let pipeline = key("7.0000000000000001");
        let digest = published.digest(pipeline).unwrap();
        let confirm = |digest: &str, who: &str| {
            let mut contribution = bench.read(&[9], OTHER);
            contribution.description.shares[0].confirmed = vec![Confirmed {
                pipeline,
                digest: digest.into(),
            }];
            bench.add(contribution, who)
        };
        assert_eq!(confirm("wrong", "ann"), (1, 0, 0));
        assert_eq!(confirm(&digest, "ann"), (2, 0, 0));
        assert_eq!(confirm(&digest, "bob"), (2, 0, 0));
        // With the pipeline 9, sent by the three of them.
        assert_eq!(confirm(&digest, "cat"), (2, 0, 2));
        assert_eq!(bench.manifest().offers.len(), 2);
        assert_eq!(bench.manifest().offers[1].packs[0].pipelines, 2);
    }

    #[test]
    fn a_new_key_signs_everything_again_and_forgets_the_votes() {
        let bench = Bench::new();
        for who in ["ann", "bob", "cat"] {
            bench.add(bench.read(&[1], DEVICE), who);
        }
        bench.add(bench.read(&[1, 2], DEVICE), "ann");
        let before = bench.manifest();
        assert_eq!(before.offers[0].systems, BTreeSet::from([16]));
        let root = bench.folder.path().join("pool");
        let mut renewed = Pool::new(&root, SigningKey::from_bytes(&[4; 32]));
        assert!(matches!(renewed.verify(), Err(Error::BadSignature)));
        let old = SigningKey::from_bytes(&[3; 32]).verifying_key();
        assert_eq!(renewed.renew(old).unwrap(), 1);
        assert_eq!(renewed.verify().unwrap(), (1, 1));
        let after = renewed.manifest(&before.subject).unwrap();
        assert_eq!(after.offers, before.offers);
        assert!(after.revision > before.revision);
        assert!(!root.join("steam-329050/votes").exists());
        // The old key no longer opens anything.
        assert!(matches!(bench.pool.verify(), Err(Error::BadSignature)));
    }

    #[test]
    fn nobody_is_named_in_what_is_public() {
        let bench = Bench::new();
        bench.add(bench.read(&[1], DEVICE), "ann-the-player");
        let votes = bench.folder.path().join("pool/steam-329050/votes");
        let votes = votes.join(format!("{}/dxvk-3.2.1.json", game().version));
        let text = fs::read_to_string(votes).unwrap();
        assert!(!text.contains("ann"), "{text}");
        assert_ne!(
            bench.pool.voter("steam-1", "ann"),
            bench.pool.voter("steam-2", "ann")
        );
    }
}
