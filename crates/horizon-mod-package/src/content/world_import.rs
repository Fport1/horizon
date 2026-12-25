//! `data/<namespace>/horizon/world_import/<name>.json`: how a mod reads what older versions of it, or its
//! Java build, saved in a world.
use super::namespaced_id;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Fields of a saved entity the game itself reads, which no mod may take out of it.
const GAME_FIELDS: [&str; 9] = [
    "id",
    "UUID",
    "Pos",
    "Motion",
    "Rotation",
    "Passengers",
    "CustomName",
    "data",
    "horizon:attachments",
];

/// One world import file.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WorldImport {
    /// `ids` apply to records saved before this DataVersion only, so a record read once is
    /// never looked through again.
    #[serde(default)]
    pub before_data_version: Option<i32>,
    /// The new id of each id the mod no longer has: a block, item, entity type, biome,
    /// enchantment or any other name a world saves.
    #[serde(default)]
    pub ids: BTreeMap<String, String>,
    /// By entity type, the fields its Java class saved, and the attachment that gets them.
    #[serde(default)]
    pub entity_data: BTreeMap<String, EntityData>,
}

/// Where the fields an entity's Java class saved go.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EntityData {
    /// The attachment that gets them, as one compound: the `namespace:name` of an
    /// `AttachmentType` with a codec.
    pub attachment: String,
    /// The names of the fields, at the top of the entity's saved data.
    pub fields: Vec<String>,
}

impl WorldImport {
    /// Refuses names that are not ids, or that belong to someone else.
    pub(super) fn check(&self, owned: &[String]) -> Result<(), String> {
        let owns = |id: &str| {
            id.split_once(':')
                .is_some_and(|(namespace, _)| owned.iter().any(|owned| owned == namespace))
        };
        if self.ids.is_empty() && self.entity_data.is_empty() {
            return Err("has neither ids nor entity_data".into());
        }
        match self.before_data_version {
            None if !self.ids.is_empty() => return Err("ids need before_data_version".into()),
            Some(version) if version <= 0 => {
                return Err(format!(
                    "before_data_version {version} is not a DataVersion"
                ));
            }
            _ => {}
        }
        for (old, new) in &self.ids {
            if !namespaced_id(old) || !owns(old) {
                return Err(format!("{old:?} is not an id in this mod's namespaces"));
            }
            if !namespaced_id(new) {
                return Err(format!("{old} becomes {new:?}, which is not an id"));
            }
            if self.ids.contains_key(new) {
                return Err(format!("{old} becomes {new}, which is renamed too"));
            }
        }
        for (kind, data) in &self.entity_data {
            if !namespaced_id(kind) || !owns(kind) {
                return Err(format!(
                    "{kind:?} is not an entity type in this mod's namespaces"
                ));
            }
            if !namespaced_id(&data.attachment) || !owns(&data.attachment) {
                return Err(format!(
                    "{kind}: attachment {:?} is not in this mod's namespaces",
                    data.attachment
                ));
            }
            if data.fields.is_empty() {
                return Err(format!("{kind}: no fields"));
            }
            if let Some(field) = (data.fields.iter()).find(|f| GAME_FIELDS.contains(&f.as_str())) {
                return Err(format!("{kind}: the game reads {field} itself"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(json: &str) -> Result<(), String> {
        let file: WorldImport = serde_json::from_str(json).map_err(|e| e.to_string())?;
        file.check(&["ruby".into(), "gems".into()])
    }

    #[test]
    fn a_mod_renames_only_its_own_ids_and_takes_only_its_own_fields() {
        check(
            r#"{"before_data_version": 5122,
                "ids": {"ruby:old_ore": "ruby:ore", "gems:icicle": "minecraft:icicle"},
                "entity_data": {"ruby:golem": {"attachment": "ruby:saved", "fields": ["Mood"]}}}"#,
        )
        .unwrap();
        for (json, why) in [
            ("{}", "neither"),
            (r#"{"ids": {"ruby:a": "ruby:b"}}"#, "before_data_version"),
            (
                r#"{"before_data_version": 5, "ids": {"minecraft:stone": "ruby:b"}}"#,
                "this mod's namespaces",
            ),
            (
                r#"{"before_data_version": 5, "ids": {"ruby:a": "Ruby B"}}"#,
                "not an id",
            ),
            (
                r#"{"before_data_version": 5, "ids": {"ruby:a": "ruby:b", "ruby:b": "ruby:c"}}"#,
                "renamed too",
            ),
            (
                r#"{"entity_data": {"minecraft:cow": {"attachment": "ruby:saved", "fields": ["Mood"]}}}"#,
                "this mod's namespaces",
            ),
            (
                r#"{"entity_data": {"ruby:golem": {"attachment": "other:saved", "fields": ["Mood"]}}}"#,
                "this mod's namespaces",
            ),
            (
                r#"{"entity_data": {"ruby:golem": {"attachment": "ruby:saved", "fields": ["UUID"]}}}"#,
                "the game reads UUID",
            ),
        ] {
            let error = check(json).unwrap_err();
            assert!(error.contains(why), "{json}: {error}");
        }
    }
}
