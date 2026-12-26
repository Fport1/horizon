//! What mods declare in `horizon/world_import/*.json`: ids they renamed, given to the datafixers
//! ([`horizon_world::datafix::renames`]), and entity fields their Java build saved, moved to an attachment as
//! an entity chunk is read ([`entity_data`]), before the game sees it. Free in a game whose mods declare none.
use horizon_core::nbt::{Compound, JavaString, Tag};
use horizon_mod_package::content::WorldImport;
use horizon_mod_runtime::attachments::ATTACHMENTS_KEY;
use horizon_world::datafix::renames::{self, Renames};
use std::{collections::HashMap, sync::OnceLock};

/// Where one entity type's fields go.
struct Fields {
    namespace: JavaString,
    name: JavaString,
    fields: Vec<JavaString>,
}

/// The entity types whose fields the loaded mods declare.
#[derive(Default)]
struct Rules {
    entities: HashMap<JavaString, Fields>,
}

static RULES: OnceLock<Rules> = OnceLock::new();

/// Sets the loaded mods' rules, once, before any world opens (false when they already were).
pub fn install<'a>(files: impl IntoIterator<Item = &'a WorldImport> + Clone) -> bool {
    let old_ids = (files.clone().into_iter())
        .filter_map(|file| Some(Renames::new(file.before_data_version?, &file.ids)));
    renames::install(old_ids.collect()) && RULES.set(Rules::new(files)).is_ok()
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
            r#"{"entity_data": {"ruby:golem": {"attachment": "ruby:java", "fields": ["Mood", "Rank"]}}}"#,
        )
        .unwrap();
        Rules::new([&file])
    }

    fn snbt(text: &str) -> Tag {
        parse_snbt(text).unwrap().0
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
