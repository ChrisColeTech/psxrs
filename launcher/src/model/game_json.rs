//! A game in the library file, read with its defaults and clamps; keys this launcher does not know
//! are kept and written back.

use super::dates;
use super::game::Game;
use super::json_fields::{bool_of, int_of, str_of};
use serde_json::{Map, Value, json};

const KNOWN: &[&str] = &[
    "id",
    "title",
    "source",
    "buildDir",
    "outputName",
    "cover",
    "background",
    "workers",
    "builtSource",
    "buildIncomplete",
    "lastPlayed",
    "lastBuilt",
    "titleId",
];

pub fn to_json(g: &Game) -> Value {
    let mut o = g.extra.clone();
    let known = json!({
        "id": g.id, "title": g.title, "source": g.source, "buildDir": g.build_dir,
        "outputName": g.output_name, "cover": g.cover, "background": g.background,
        "workers": g.workers, "builtSource": g.built_source,
        "buildIncomplete": g.build_incomplete, "lastPlayed": dates::format(&g.last_played),
        "lastBuilt": dates::format(&g.last_built), "titleId": g.title_id,
    });
    if let Value::Object(map) = known {
        o.extend(map);
    }
    Value::Object(o)
}

pub fn from_json(value: &Value) -> Game {
    let empty = Map::new();
    let o = value.as_object().unwrap_or(&empty);
    Game {
        id: str_of(o, "id"),
        title: str_of(o, "title"),
        source: str_of(o, "source"),
        build_dir: str_of(o, "buildDir"),
        output_name: str_of(o, "outputName"),
        cover: str_of(o, "cover"),
        background: str_of(o, "background"),
        built_source: str_of(o, "builtSource"),
        build_incomplete: bool_of(o, "buildIncomplete", false),
        workers: int_of(o, "workers", 0).clamp(0, 64),
        last_played: dates::parse(&str_of(o, "lastPlayed")),
        last_built: dates::parse(&str_of(o, "lastBuilt")),
        title_id: str_of(o, "titleId"),
        extra: o
            .iter()
            .filter(|(k, _)| !KNOWN.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    }
}
