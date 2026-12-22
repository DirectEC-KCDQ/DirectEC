// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What a recipe holds, and the others it needs.

use crate::foz::{read_hash, Archive, Entry, Key, Kind, Writer};
use crate::{hex, spirv, Error, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Pipelines made from others, themselves made from others: nobody goes that far.
const DEEPEST: usize = 16;

/// Name of the only member of each kind of recipe, besides its version.
fn members(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Application => &["applicationInfo", "physicalDeviceFeatures"],
        Kind::Sampler => &["samplers"],
        Kind::SetLayout => &["setLayouts"],
        Kind::PipelineLayout => &["pipelineLayouts"],
        Kind::Shader => &["shaderModules"],
        Kind::RenderPass => &["renderPasses", "renderPasses2"],
        Kind::Graphics => &["graphicsPipelines"],
        Kind::Compute => &["computePipelines"],
        Kind::Link => &["link"],
        Kind::RayTracing => &["raytracingPipelines"],
    }
}

/// A recipe that was read and checked.
#[derive(Debug, Clone)]
pub struct Recipe {
    /// In the order they are first named.
    pub needs: Vec<Key>,
    /// Names the content, whatever its compression.
    digest: [u8; 32],
    /// Of a [`Kind::Link`]: a recipe, and the application it was made by.
    link: Option<(Key, Key)>,
}

/// Reads a recipe, which may come from anyone.
pub fn read(key: Key, content: &[u8]) -> Result<Recipe> {
    let damaged = || Error::Damaged(key.to_string());
    let end = content.iter().position(|&byte| byte == 0);
    let (text, binary) = match end {
        Some(end) => (&content[..end], &content[end + 1..]),
        None => (content, &[][..]),
    };
    let document: Value = serde_json::from_slice(text).map_err(|_| damaged())?;
    let document = document.as_object().ok_or_else(damaged)?;
    if !document
        .get("version")
        .and_then(Value::as_u64)
        .is_some_and(|version| (5..=6).contains(&version))
    {
        return Err(damaged());
    }
    // Fossilize would also create anything else it finds there.
    let allowed = members(key.kind);
    let expected = if key.kind == Kind::Application { 3 } else { 2 };
    let is_expected = |name: &String| name == "version" || allowed.contains(&name.as_str());
    if document.len() != expected || !document.keys().all(is_expected) {
        return Err(damaged());
    }
    if key.kind != Kind::Shader && !binary.is_empty() {
        return Err(damaged());
    }
    let mut recipe = Recipe {
        needs: Vec::new(),
        digest: Sha256::digest(content).into(),
        link: None,
    };
    let body = allowed.iter().find_map(|name| document.get(*name));
    let body = body.and_then(Value::as_object).ok_or_else(damaged)?;
    match key.kind {
        Kind::Application => return Ok(recipe),
        Kind::Link => {
            recipe.link = Some(read_link(body).ok_or_else(damaged)?);
            return Ok(recipe);
        }
        _ => {}
    }
    let (name, value) = body.iter().next().ok_or_else(damaged)?;
    if body.len() != 1 || read_hash(name) != Some(key.hash) {
        return Err(damaged());
    }
    if key.kind == Kind::Shader {
        check_shader(value, binary).map_err(|reason| Error::Damaged(format!("{key}: {reason}")))?;
    }
    visit(value, key.kind, &mut recipe.needs).ok_or_else(damaged)?;
    Ok(recipe)
}

fn read_link(link: &serde_json::Map<String, Value>) -> Option<(Key, Key)> {
    let hash = |name| read_hash(link.get(name)?.as_str()?);
    let kind = Kind::from_number(link.get("tag")?.as_u64()?)?;
    let recipe = Key {
        kind,
        hash: hash("hash")?,
    };
    let application = Key {
        kind: Kind::Application,
        hash: hash("application")?,
    };
    Some((recipe, application))
}

fn check_shader(value: &Value, binary: &[u8]) -> Result<(), &'static str> {
    unpack_shader(value, binary)
        .ok_or("damaged code")
        .and_then(|code| spirv::check(&code))
}

fn unpack_shader(value: &Value, binary: &[u8]) -> Option<Vec<u32>> {
    let number = |name| value.get(name)?.as_u64();
    let size = usize::try_from(number("codeSize")?).ok()?;
    let is_whole = number("varintOffset")? == 0 && number("varintSize")? == binary.len() as u64;
    if !is_whole || size % 4 != 0 {
        return None;
    }
    spirv::unpack(binary, size / 4)
}

/// The code of a shader, for the official validator.
pub fn shader_code(content: &[u8]) -> Option<Vec<u32>> {
    let end = content.iter().position(|&byte| byte == 0)?;
    let document: Value = serde_json::from_slice(&content[..end]).ok()?;
    let module = document
        .get("shaderModules")?
        .as_object()?
        .values()
        .next()?;
    unpack_shader(module, &content[end + 1..])
}

/// Adds the recipe with this name, unless it is zero, which stands for nothing.
fn need(kind: Kind, name: &Value, needs: &mut Vec<Key>) -> Option<()> {
    let hash = read_hash(name.as_str()?)?;
    let key = Key { kind, hash };
    if hash != 0 && !needs.contains(&key) {
        needs.push(key);
    }
    Some(())
}

/// `None` if a name is not one.
fn visit(value: &Value, kind: Kind, needs: &mut Vec<Key>) -> Option<()> {
    let object = match value {
        Value::Array(items) => return items.iter().try_for_each(|item| visit(item, kind, needs)),
        Value::Object(object) => object,
        _ => return Some(()),
    };
    for (name, value) in object {
        let named = match name.as_str() {
            // Also the name of the layout of an image, which is a number.
            "layout" if value.is_string() => Kind::PipelineLayout,
            "renderPass" => Kind::RenderPass,
            "module" => Kind::Shader,
            "setLayouts" => Kind::SetLayout,
            "immutableSamplers" => Kind::Sampler,
            "libraries" | "basePipelineHandle" => kind,
            _ => {
                visit(value, kind, needs)?;
                continue;
            }
        };
        match value {
            Value::Array(names) => names.iter().try_for_each(|name| need(named, name, needs))?,
            name => need(named, name, needs)?,
        }
    }
    Some(())
}

/// The recipes of several archives, seen as one: the first one with a key wins.
#[derive(Default)]
pub struct Collection {
    archives: Vec<Archive>,
    places: HashMap<Key, (usize, Entry)>,
    pipelines: Vec<Key>,
    links: Vec<Key>,
    read: HashMap<Key, Option<Recipe>>,
}

impl Collection {
    pub fn open<P: AsRef<Path>>(paths: impl IntoIterator<Item = P>) -> Result<Self> {
        let mut collection = Self::default();
        for path in paths {
            collection.add(Archive::open(path.as_ref())?);
        }
        Ok(collection)
    }

    pub fn add(&mut self, archive: Archive) {
        let index = self.archives.len();
        for entry in archive.entries() {
            if self.places.contains_key(&entry.key) {
                continue;
            }
            self.places.insert(entry.key, (index, *entry));
            if entry.key.kind.is_pipeline() {
                self.pipelines.push(entry.key);
            } else if entry.key.kind == Kind::Link {
                self.links.push(entry.key);
            }
        }
        self.archives.push(archive);
    }

    /// In the order they were first used.
    pub fn pipelines(&self) -> &[Key] {
        &self.pipelines
    }

    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.places.keys().copied()
    }

    pub fn content(&mut self, key: Key) -> Result<Vec<u8>> {
        let (archive, entry) = *self
            .places
            .get(&key)
            .ok_or_else(|| Error::Missing(key.to_string()))?;
        self.archives[archive].content(&entry)
    }

    /// `None` if it is missing or damaged.
    fn recipe(&mut self, key: Key) -> Option<&Recipe> {
        if !self.read.contains_key(&key) {
            let recipe = self.content(key).and_then(|content| read(key, &content));
            self.read.insert(key, recipe.ok());
        }
        self.read.get(&key)?.as_ref()
    }

    /// A recipe and all it needs, which come before it.
    pub fn closure(&mut self, key: Key) -> Result<Vec<Key>> {
        let mut found = Vec::new();
        self.follow(key, &mut Vec::new(), &mut HashSet::new(), &mut found)?;
        Ok(found)
    }

    fn follow(
        &mut self,
        key: Key,
        path: &mut Vec<Key>,
        seen: &mut HashSet<Key>,
        found: &mut Vec<Key>,
    ) -> Result<()> {
        if path.contains(&key) || path.len() > DEEPEST {
            return Err(Error::Damaged(format!("{key} is made from itself")));
        }
        if !seen.insert(key) {
            return Ok(());
        }
        let needs = self
            .recipe(key)
            .ok_or_else(|| Error::Missing(key.to_string()))?
            .needs
            .clone();
        path.push(key);
        for need in needs {
            self.follow(need, path, seen, found)?;
        }
        path.pop();
        found.push(key);
        Ok(())
    }

    /// Names a pipeline with everything it is made of: two players have the same one if,
    /// and only if, every byte is the same.
    pub fn digest(&mut self, key: Key) -> Result<String> {
        let mut parts = self.closure(key)?;
        parts.sort_unstable();
        let mut hasher = Sha256::new();
        for part in parts {
            let recipe = self
                .recipe(part)
                .ok_or_else(|| Error::Missing(part.to_string()))?;
            hasher.update(part.to_string());
            hasher.update(recipe.digest);
        }
        Ok(hex(&hasher.finalize()[..16]))
    }

    /// Which application each pipeline was made by, with the recipe that tells it.
    pub fn applications(&mut self) -> HashMap<Key, (Key, Key)> {
        let mut applications = HashMap::new();
        for link in self.links.clone() {
            if let Some((recipe, application)) = self.recipe(link).and_then(|recipe| recipe.link) {
                applications.entry(recipe).or_insert((application, link));
            }
        }
        applications
    }

    /// Copies what `writer` does not have yet.
    pub fn copy(&mut self, keys: &[Key], writer: &mut Writer) -> Result<()> {
        for key in keys {
            let (archive, entry) = *self
                .places
                .get(key)
                .ok_or_else(|| Error::Missing(key.to_string()))?;
            writer.copy(&mut self.archives[archive], &entry)?;
        }
        Ok(())
    }

    /// Bytes these recipes take in an archive.
    pub fn length(&self, keys: &[Key]) -> u64 {
        keys.iter()
            .filter_map(|key| self.places.get(key))
            .map(|(_, entry)| entry.length())
            .sum()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::spirv::tests::{pack, shader};
    use std::path::PathBuf;

    pub(crate) fn key(text: &str) -> Key {
        text.parse().unwrap()
    }

    pub(crate) fn shader_recipe(number: u32) -> (Key, Vec<u8>) {
        let code = shader(number);
        let data = pack(&code);
        let hash = u64::from(number) + 0x5000;
        let mut content = format!(
            "{{\"version\":6,\"shaderModules\":{{\"{hash:016x}\":{{\"varintOffset\":0,\
             \"varintSize\":{},\"codeSize\":{},\"flags\":0}}}}}}",
            data.len(),
            code.len() * 4
        )
        .into_bytes();
        content.push(0);
        content.extend(data);
        (
            Key {
                kind: Kind::Shader,
                hash,
            },
            content,
        )
    }

    /// Compute pipelines `7.…<number>` with their shader, their layout and their links.
    pub(crate) fn archive(path: PathBuf, numbers: impl IntoIterator<Item = u32>) -> PathBuf {
        let mut writer = Writer::create(&path).unwrap();
        let application = "{\"version\":6,\"applicationInfo\":{\"engineName\":\"DXVK\"},\
                           \"physicalDeviceFeatures\":{\"robustBufferAccess\":1}}";
        writer
            .add(key("0.00000000000000aa"), application.as_bytes())
            .unwrap();
        for number in numbers {
            let hash = format!("{number:016x}");
            let link = format!(
                "{{\"version\":6,\"link\":{{\"application\":\"00000000000000aa\",\"tag\":7,\
                 \"hash\":\"{hash}\"}}}}"
            );
            writer
                .add(key(&format!("8.{hash}")), link.as_bytes())
                .unwrap();
            let layout = "{\"version\":6,\"pipelineLayouts\":{\"0000000000000033\":{\"flags\":0,\
                          \"setLayouts\":[\"0000000000000000\"]}}}";
            writer
                .add(key("3.0000000000000033"), layout.as_bytes())
                .unwrap();
            let (module, content) = shader_recipe(number);
            writer.add(module, &content).unwrap();
            writer
                .add(
                    key(&format!("7.{hash}")),
                    pipeline(&hash, module.hash, "0000000000000000").as_bytes(),
                )
                .unwrap();
        }
        writer.finish().unwrap();
        path
    }

    pub(crate) fn pipeline(hash: &str, module: u64, base: &str) -> String {
        format!(
            "{{\"version\":6,\"computePipelines\":{{\"{hash}\":{{\"flags\":0,\
             \"layout\":\"0000000000000033\",\"basePipelineHandle\":\"{base}\",\
             \"basePipelineIndex\":-1,\"stage\":{{\"flags\":0,\"stage\":32,\
             \"module\":\"{module:016x}\",\"name\":\"main\"}}}}}}}}"
        )
    }

    #[test]
    fn a_pipeline_comes_after_all_it_needs() {
        let folder = tempfile::tempdir().unwrap();
        let path = archive(folder.path().join("a.foz"), [1, 2]);
        let mut collection = Collection::open([path]).unwrap();
        assert_eq!(
            collection.pipelines(),
            [key("7.0000000000000001"), key("7.0000000000000002")]
        );
        let mut closure = collection.closure(key("7.0000000000000002")).unwrap();
        assert_eq!(closure.pop(), Some(key("7.0000000000000002")));
        closure.sort_unstable();
        assert_eq!(
            closure,
            [key("3.0000000000000033"), key("4.0000000000005002")]
        );
        let applications = collection.applications();
        assert_eq!(
            applications[&key("7.0000000000000001")],
            (key("0.00000000000000aa"), key("8.0000000000000001"))
        );
    }

    #[test]
    fn the_same_name_with_other_code_is_another_pipeline() {
        let folder = tempfile::tempdir().unwrap();
        let good = archive(folder.path().join("a.foz"), [1]);
        let same = archive(folder.path().join("b.foz"), [2, 1]);
        let other = folder.path().join("c.foz");
        let mut writer = Writer::create(&other).unwrap();
        // The shader of another pipeline, under the name of the first one.
        let (_, mut content) = shader_recipe(2);
        let name = content.windows(4).position(|text| text == b"5002").unwrap();
        content[name + 3] = b'1';
        let is_valid = read(key("4.0000000000005001"), &content).is_ok();
        assert!(is_valid);
        writer.add(key("4.0000000000005001"), &content).unwrap();
        writer.finish().unwrap();
        let pipeline = key("7.0000000000000001");
        let digest = |paths: &[&PathBuf]| {
            let mut collection = Collection::open(paths).unwrap();
            collection.digest(pipeline).unwrap()
        };
        assert_eq!(digest(&[&good]), digest(&[&same]));
        assert_ne!(digest(&[&good]), digest(&[&other, &good]));
    }

    #[test]
    fn incomplete_or_endless_pipelines_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.foz");
        let mut writer = Writer::create(&path).unwrap();
        let (one, two) = ("0000000000000001", "0000000000000002");
        for (hash, base) in [(one, two), (two, one)] {
            writer
                .add(
                    key(&format!("7.{hash}")),
                    pipeline(hash, 0, base).as_bytes(),
                )
                .unwrap();
        }
        let layout = "{\"version\":6,\"pipelineLayouts\":{\"0000000000000033\":{\"flags\":0}}}";
        writer
            .add(key("3.0000000000000033"), layout.as_bytes())
            .unwrap();
        writer
            .add(
                key("7.0000000000000003"),
                pipeline("0000000000000003", 9, "0000000000000000").as_bytes(),
            )
            .unwrap();
        writer.finish().unwrap();
        let mut collection = Collection::open([path]).unwrap();
        assert!(matches!(
            collection.closure(key("7.0000000000000001")),
            Err(Error::Damaged(_))
        ));
        assert!(matches!(
            collection.closure(key("7.0000000000000003")),
            Err(Error::Missing(_))
        ));
    }

    #[test]
    fn a_recipe_only_holds_what_its_name_says() {
        let (module, content) = shader_recipe(1);
        assert!(read(module, &content).is_ok());
        let text = pipeline("0000000000000001", 1, "0000000000000000");
        let named = key("7.0000000000000001");
        assert_eq!(read(named, text.as_bytes()).unwrap().needs.len(), 2);
        for (key, content) in [
            // Another name, another kind, something more, something after.
            (key("7.0000000000000002"), text.clone().into_bytes()),
            (key("6.0000000000000001"), text.clone().into_bytes()),
            (
                named,
                text.replace("\"version\":6", "\"version\":6,\"samplers\":{}")
                    .into_bytes(),
            ),
            (named, format!("{text}\0more").into_bytes()),
            (
                named,
                text.replace("\"version\":6", "\"version\":7").into_bytes(),
            ),
            (
                named,
                text.replace("0000000000000033", "../33").into_bytes(),
            ),
            (named, b"[]".to_vec()),
            (module, content[..content.len() - 1].to_vec()),
        ] {
            assert!(read(key, &content).is_err(), "{key}");
        }
    }

    #[test]
    fn the_code_of_a_shader_is_given_to_the_validator() {
        let (_, content) = shader_recipe(3);
        assert_eq!(shader_code(&content).unwrap(), shader(3));
    }
}
