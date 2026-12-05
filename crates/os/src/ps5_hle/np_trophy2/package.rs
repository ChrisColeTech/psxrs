//! A PS5 trophy package, `sce_sys/trophy2/trophyNN.ucp`: a container of named files (all
//! integers big-endian: magic `0xB228C60A` +0, version 1 +4, size u64 +8, file count u32
//! +0x10, table offset u32 +0x14; entries from table + 0x20, 0x40 bytes each, a 0x20-byte
//! name, then offset and length u64), holding `tropconf.json` (the trophies: id, grade
//! P/G/S/B, group, platinum, hidden, reward, unlock condition) and `tropmeta_<locale>.json`
//! (the title, group and trophy names).
//!
//! reference-matched: rps5e `ps5hle/np_trophy2/package.rs` (the container, the fields read,
//! group -1 for the base game named after the title, ids as numbers or decimal text, at most
//! 1,000 trophies and 50 groups); GTA VI's `trophy00.ucp` (70 files, 55 trophies) matches.

use std::collections::BTreeMap;

use crate::json2::tree::{Tree, parse};

const MAGIC: u32 = 0xb228_c60a;
const ENTRY: usize = 0x40;
const NAME: usize = 0x20;
const MOST_TROPHIES: usize = 1000;
const MOST_GROUPS: usize = 50;
pub(super) const BASE_GROUP: i32 = -1;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Trophy {
    pub id: i32,
    pub group: i32,
    /// 1 platinum, 2 gold, 3 silver, 4 bronze.
    pub grade: u32,
    pub hidden: bool,
    pub reward: bool,
    /// The target of a progressive trophy.
    pub target: Option<u64>,
    pub name: String,
    pub detail: String,
    pub reward_name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Package {
    pub title: String,
    pub groups: BTreeMap<i32, String>,
    pub trophies: BTreeMap<i32, Trophy>,
}

fn be(bytes: &[u8], at: usize, size: usize) -> Option<u64> {
    let field = bytes.get(at..at + size)?;
    Some(
        field
            .iter()
            .fold(0, |value, byte| value << 8 | u64::from(*byte)),
    )
}

/// The container's files by name.
fn files(bytes: &[u8]) -> Option<BTreeMap<Vec<u8>, &[u8]>> {
    if be(bytes, 0, 4)? != u64::from(MAGIC) || be(bytes, 4, 4)? != 1 {
        return None;
    }
    let (count, table) = (be(bytes, 0x10, 4)? as usize, be(bytes, 0x14, 4)? as usize);
    let mut files = BTreeMap::new();
    for index in 0..count {
        let at = table.checked_add(0x20 + index * ENTRY)?;
        let name = bytes.get(at..at + NAME)?;
        let name = name.split(|byte| *byte == 0).next().unwrap_or_default();
        let (offset, length) = (be(bytes, at + NAME, 8)?, be(bytes, at + NAME + 8, 8)?);
        let end = offset.checked_add(length)?;
        files.insert(name.to_vec(), bytes.get(offset as usize..end as usize)?);
    }
    Some(files)
}

fn member<'a>(tree: &'a Tree, key: &str) -> Option<&'a Tree> {
    match tree {
        Tree::Object(members) => members
            .iter()
            .rev()
            .find(|(name, _)| name == key.as_bytes())
            .map(|(_, value)| value),
        _ => None,
    }
}

fn text(tree: Option<&Tree>) -> Option<String> {
    match tree? {
        Tree::String(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    }
}

fn flag(tree: Option<&Tree>) -> bool {
    matches!(tree, Some(Tree::Boolean(true)))
}

/// A non-negative number or decimal text.
fn number(tree: Option<&Tree>) -> Option<u64> {
    match tree? {
        Tree::Unsigned(value) => Some(*value),
        Tree::Integer(value) => u64::try_from(*value).ok(),
        Tree::String(digits) if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) => {
            std::str::from_utf8(digits).ok()?.parse().ok()
        }
        _ => None,
    }
}

fn id(tree: Option<&Tree>) -> Option<i32> {
    i32::try_from(number(tree)?).ok()
}

fn list(tree: Option<&Tree>) -> &[Tree] {
    match tree {
        Some(Tree::Array(items)) => items,
        _ => &[],
    }
}

fn trophy(definition: &Tree) -> Option<Trophy> {
    let grade = text(member(definition, "grade"))?;
    let grade = match grade.as_str() {
        "P" => 1,
        "G" => 2,
        "S" => 3,
        "B" => 4,
        _ => return None,
    };
    let group = match member(definition, "groupId") {
        Some(group) => id(Some(group))?,
        None => BASE_GROUP,
    };
    let condition = member(definition, "unlockCondition");
    let progressive = condition.is_some_and(|condition| flag(member(condition, "progressive")));
    let target = condition.and_then(|condition| number(member(condition, "targetValue")));
    Some(Trophy {
        id: id(member(definition, "id"))?,
        group,
        grade,
        hidden: flag(member(definition, "hidden")),
        reward: flag(member(definition, "hasReward")),
        target: target.filter(|_| progressive),
        ..Trophy::default()
    })
}

/// The package in `bytes`, its texts in `locale` (else the package's default language).
pub(super) fn parse_package(bytes: &[u8], locale: &str) -> Option<Package> {
    let files = files(bytes)?;
    let conf = parse(files.get(b"tropconf.json".as_slice())?)?;
    let default = text(member(&conf, "defaultLanguage"))?;
    let meta = [locale, &default].into_iter().find_map(|language| {
        let name = format!("tropmeta_{language}.json");
        parse(files.get(name.as_bytes())?)
    })?;
    let texts = member(&meta, "metadata")?;
    let title = text(member(member(texts, "titleMetadata")?, "name"))?;
    let mut package = Package {
        title: title.clone(),
        ..Package::default()
    };
    package.groups.insert(BASE_GROUP, title);
    let definitions = list(member(&conf, "trophies"));
    if definitions.len() > MOST_TROPHIES {
        return None;
    }
    for definition in definitions {
        let trophy = trophy(definition)?;
        package.groups.entry(trophy.group).or_default();
        if package.groups.len() > MOST_GROUPS || package.trophies.contains_key(&trophy.id) {
            return None;
        }
        package.trophies.insert(trophy.id, trophy);
    }
    for group in list(member(texts, "groupMetadata")) {
        let (Some(id), Some(name)) = (id(member(group, "id")), text(member(group, "name"))) else {
            continue;
        };
        if let Some(slot) = package.groups.get_mut(&id) {
            *slot = name;
        }
    }
    for names in list(member(texts, "trophyMetadata")) {
        let Some(trophy) = id(member(names, "id")).and_then(|id| package.trophies.get_mut(&id))
        else {
            continue;
        };
        trophy.name = text(member(names, "name")).unwrap_or_default();
        trophy.detail = text(member(names, "detail")).unwrap_or_default();
        trophy.reward_name = text(member(names, "reward")).unwrap_or_default();
    }
    Some(package)
}
