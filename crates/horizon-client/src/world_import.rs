//! What mods declare in `horizon/world_import/*.json`, applied to a world's records as they are read:
//! ids they renamed ([`rename`]) and entity fields their Java build saved ([`entity_data`]).
//!
//! Both run where the record is read, before the game sees it, and neither costs anything in a
//! game whose mods declare none. Ids are looked for only in a record older than the declaration's
//! DataVersion, which it no longer is once saved.
use horizon_core::nbt::{Compound, JavaString, Tag};
use horizon_mod_package::content::WorldImport;
use horizon_mod_runtime::attachments::ATTACHMENTS_KEY;
use std::{collections::HashMap, sync::OnceLock};

/// The renames of one DataVersion.
struct Renames {
    before: i32,
    /// `namespace:` of every old id, to pass over most strings without hashing them.
    namespaces: Vec<JavaString>,
    ids: HashMap<JavaString, JavaString>,
}

/// Where one entity type's fields go.
struct Fields {
    namespace: JavaString,
    name: JavaString,
    fields: Vec<JavaString>,
}

/// Every loaded mod's declarations.
#[derive(Default)]
pub struct Rules {
    renames: Vec<Renames>,
    entities: HashMap<JavaString, Fields>,
}

static RULES: OnceLock<Rules> = OnceLock::new();

/// Sets the loaded mods' rules, once, before any world opens (false when they already were).
pub fn install<'a>(files: impl IntoIterator<Item = &'a WorldImport>) -> bool {
    RULES.set(Rules::new(files)).is_ok()
}

/// Gives the ids in `record`, saved at `version`, the names the loaded mods have for them now.
pub fn rename(record: &mut Tag, version: i64) {
    if let Some(rules) = RULES.get() {
        rules.rename(record, version);
    }
}

/// Moves the fields the loaded mods declare from each entity of an entity chunk, and from its
/// passengers, to the attachment they name.
pub fn entity_data(chunk: &mut Tag) {
    if let Some(rules) = RULES.get() {
        rules.entity_data(chunk);
    }
}

impl Rules {
    fn new<'a>(files: impl IntoIterator<Item = &'a WorldImport>) -> Self {
        let mut rules = Self::default();
        for file in files {
            if let Some(before) = file.before_data_version.filter(|_| !file.ids.is_empty()) {
                rules.renames.push(Renames::new(before, &file.ids));
            }
            for (kind, data) in &file.entity_data {
                let Some((namespace, name)) = data.attachment.split_once(':') else {
                    continue;
                };
                let fields = Fields {
                    namespace: namespace.into(),
                    name: name.into(),
                    fields: data.fields.iter().map(|f| f.as_str().into()).collect(),
                };
                if rules.entities.insert(kind.as_str().into(), fields).is_some() {
                    log::warn!("Horizon: the saved data of {kind} is declared twice; the last one counts");
                }
            }
        }
        rules
    }

    fn rename(&self, record: &mut Tag, version: i64) {
        for renames in &self.renames {
            if version < i64::from(renames.before) {
                renames.walk(record);
            }
        }
    }

    fn entity_data(&self, chunk: &mut Tag) {
        if self.entities.is_empty() {
            return;
        }
        if let Some(Tag::List(entities)) = chunk.get_mut("Entities") {
            entities.iter_mut().for_each(|entity| self.entity(entity));
        }
    }

    fn entity(&self, entity: &mut Tag) {
        let Tag::Compound(saved) = entity else { return };
        if let Some(Tag::List(riders)) = saved.get_mut(&"Passengers".into()) {
            riders.iter_mut().for_each(|rider| self.entity(rider));
        }
        if let Some(Tag::String(kind)) = saved.get(&"id".into())
            && let Some(fields) = self.entities.get(kind)
        {
            fields.take(saved);
        }
    }
}

impl Renames {
    fn new(before: i32, ids: &std::collections::BTreeMap<String, String>) -> Self {
        let mut namespaces: Vec<JavaString> = Vec::new();
        for (namespace, _) in ids.keys().filter_map(|id| id.split_once(':')) {
            let namespace = JavaString::from(format!("{namespace}:").as_str());
            if !namespaces.contains(&namespace) {
                namespaces.push(namespace);
            }
        }
        let ids = (ids.iter())
            .map(|(old, new)| (old.as_str().into(), new.as_str().into()))
            .collect();
        Self {
            before,
            namespaces,
            ids,
        }
    }

    fn new_id(&self, text: &JavaString) -> Option<&JavaString> {
        (self.namespaces.iter())
            .any(|namespace| text.0.starts_with(&namespace.0))
            .then(|| self.ids.get(text))?
    }

    /// Renames every string that is an old id, and every key: an item's enchantments are saved
    /// under theirs. The nesting is the readers' limit at most.
    fn walk(&self, tag: &mut Tag) {
        match tag {
            Tag::String(text) => {
                if let Some(new) = self.new_id(text) {
                    text.clone_from(new);
                }
            }
            Tag::List(values) => values.iter_mut().for_each(|value| self.walk(value)),
            Tag::Compound(fields) => {
                let mut renamed: Vec<(JavaString, &JavaString)> = Vec::new();
                for (key, value) in fields.iter_mut() {
                    self.walk(value);
                    if let Some(new) = self.new_id(key) {
                        renamed.push((key.clone(), new));
                    }
                }
                for (old, new) in renamed {
                    if let Some(value) = fields.remove(&old) {
                        fields.entry(new.clone()).or_insert(value);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Fields {
    /// An entity that has the attachment already keeps it: these fields were read before.
    fn take(&self, saved: &mut Compound) {
        let taken: Compound = (self.fields.iter())
            .filter_map(|field| saved.remove_entry(field))
            .collect();
        if taken.is_empty() {
            return;
        }
        let empty = || Tag::Compound(Compound::new());
        let attachments = saved.entry(ATTACHMENTS_KEY.into()).or_insert_with(empty);
        if let Tag::Compound(namespaces) = attachments
            && let Tag::Compound(names) = (namespaces.entry(self.namespace.clone())).or_insert_with(empty)
        {
            (names.entry(self.name.clone())).or_insert(Tag::Compound(taken));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::nbt::parse_snbt;

    fn rules() -> Rules {
        let file: WorldImport = serde_json::from_str(
            r#"{"before_data_version": 5122,
                "ids": {"ruby:icicle": "minecraft:icicle", "ruby:old_edge": "ruby:edge"},
                "entity_data": {"ruby:golem": {"attachment": "ruby:java", "fields": ["Mood", "Rank"]}}}"#,
        )
        .unwrap();
        Rules::new([&file])
    }

    fn snbt(text: &str) -> Tag {
        parse_snbt(text).unwrap().0
    }

    /// Block names, item ids and the keys of enchantments follow; other text does not.
    #[test]
    fn an_older_record_gets_the_new_ids_wherever_they_are_saved() {
        let mut chunk = snbt(
            r#"{palette: [{Name: "ruby:icicle", Properties: {hanging: "true"}}, {Name: "ruby:ore"}],
                Items: [{id: "ruby:icicle", components: {enchantments: {"ruby:old_edge": 2}}}],
                note: "ruby:icicle is cold"}"#,
        );
        let current = chunk.clone();
        rules().rename(&mut chunk, 5122);
        assert_eq!(chunk, current, "a record of that DataVersion is not looked through");
        rules().rename(&mut chunk, 3955);
        assert_eq!(
            chunk,
            snbt(
                r#"{palette: [{Name: "minecraft:icicle", Properties: {hanging: "true"}}, {Name: "ruby:ore"}],
                    Items: [{id: "minecraft:icicle", components: {enchantments: {"ruby:edge": 2}}}],
                    note: "ruby:icicle is cold"}"#
            )
        );
    }

    #[test]
    fn declared_fields_reach_the_attachment_once_and_riders_too() {
        let mut chunk = snbt(
            r#"{Entities: [
                {id: "ruby:golem", Mood: 3, Rank: "old", Health: 9.0f, "horizon:attachments": {other: {a: {}}}},
                {id: "minecraft:pig", Mood: 1, Passengers: [{id: "ruby:golem", Mood: 7}]},
                {id: "ruby:golem", Mood: 5, "horizon:attachments": {ruby: {java: {Mood: 4}}}}]}"#,
        );
        rules().entity_data(&mut chunk);
        assert_eq!(
            chunk,
            snbt(
                r#"{Entities: [
                    {id: "ruby:golem", Health: 9.0f,
                     "horizon:attachments": {other: {a: {}}, ruby: {java: {Mood: 3, Rank: "old"}}}},
                    {id: "minecraft:pig", Mood: 1,
                     Passengers: [{id: "ruby:golem", "horizon:attachments": {ruby: {java: {Mood: 7}}}}]},
                    {id: "ruby:golem", "horizon:attachments": {ruby: {java: {Mood: 4}}}}]}"#
            )
        );
    }
}
