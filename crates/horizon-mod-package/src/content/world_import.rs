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
    /// The files its Java build saved in a dimension's `data` folder (`SavedData`), by their
    /// path there without `.dat`, and the attachment of the level that gets each one's data.
    #[serde(default)]
    pub saved_data: BTreeMap<String, String>,
    /// The attachments its Java build saved with players and entities (Fabric's attachment API,
    /// NeoForge's data attachments), read by an attachment of the same id.
    #[serde(default)]
    pub java_attachments: Vec<String>,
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
        if self.ids.is_empty()
            && self.entity_data.is_empty()
            && self.saved_data.is_empty()
            && self.java_attachments.is_empty()
        {
            return Err("has neither ids, entity_data, saved_data nor java_attachments".into());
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
        for (file, attachment) in &self.saved_data {
            if !(file.split('/')).all(mod_vocab::ConfigPath::is_valid_name) {
                return Err(format!("{file:?} is not a file of a data folder"));
            }
            if file.starts_with("minecraft/") || file.starts_with("horizon/") {
                return Err(format!("{file}: the game reads that file itself"));
            }
            if !namespaced_id(attachment) || !owns(attachment) {
                return Err(format!(
                    "{file}: attachment {attachment:?} is not in this mod's namespaces"
                ));
            }
        }
        if let Some(id) = (self.java_attachments.iter()).find(|id| !namespaced_id(id) || !owns(id)) {
            return Err(format!("{id:?} is not an attachment in this mod's namespaces"));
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
                "entity_data": {"ruby:golem": {"attachment": "ruby:saved", "fields": ["Mood"]}},
                "saved_data": {"ruby_market": "ruby:market", "gems/bank": "gems:bank"},
                "java_attachments": ["ruby:rank"]}"#,
        )
        .unwrap();
        for (json, why) in [
            ("{}", "neither"),
            (r#"{"saved_data": {"../level": "ruby:a"}}"#, "not a file"),
            (
                r#"{"saved_data": {"minecraft/raids": "ruby:a"}}"#,
                "the game reads",
            ),
            (
                r#"{"saved_data": {"ruby_market": "other:a"}}"#,
                "this mod's namespaces",
            ),
            (
                r#"{"java_attachments": ["other:rank"]}"#,
                "this mod's namespaces",
            ),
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
