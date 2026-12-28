//! What mods declare in `horizon/world_import/*.json`: ids they renamed, given to the datafixers
//! ([`horizon_world::datafix::renames`]), and entity fields their Java build saved, moved to an attachment as
//! an entity chunk is read ([`entity_data`]), before the game sees it. The files and attachments a Java build kept in
//! the world reach attachments as a level ([`saved_data`]), a player ([`player_data`]) or an entity is read. Free in
//! a game whose mods declare none.
use crate::save::{DatIssue, try_read_dat};
use horizon_core::nbt::{Compound, JavaString, Tag};
use horizon_mod_package::content::WorldImport;
use horizon_mod_runtime::attachments::ATTACHMENTS_KEY;
use horizon_world::datafix::{
    self, JAVA_ATTACHMENTS,
    renames::{self, Renames},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// Where one entity type's fields go.
struct Fields {
    namespace: JavaString,
    name: JavaString,
    fields: Vec<JavaString>,
}

/// What the loaded mods declare.
#[derive(Default)]
struct Rules {
    entities: HashMap<JavaString, Fields>,
    /// A file of a level's `data` folder, without `.dat`, and its attachment's namespace and name.
    files: Vec<(String, (JavaString, JavaString))>,
    /// The Java attachments: the id they are saved under, and its namespace and name.
    java: Vec<(JavaString, (JavaString, JavaString))>,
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

/// Reads the files the loaded mods declare from the `data` folders of the level saved in `root`
/// into `attachments`, its attachment compound as saved. One that is there already stays, so each
/// file is read once; it is not changed.
pub fn saved_data(root: &Path, attachments: &mut Compound) {
    if let Some(rules) = RULES.get() {
        rules.saved_data(root, attachments);
    }
}

/// Moves the Java attachments the loaded mods declare in a player's saved data to their own.
pub fn player_data(player: &mut Tag) {
    if let Some(rules) = RULES.get()
        && let Tag::Compound(saved) = player
    {
        rules.java_attachments(saved);
    }
}

fn split(id: &str) -> Option<(JavaString, JavaString)> {
    id.split_once(':')
        .map(|(namespace, name)| (namespace.into(), name.into()))
}

/// The level's `data` folder, then where a world of before 26.1 has it.
fn data_folders(root: &Path) -> Vec<PathBuf> {
    let mut folders = vec![root.join("data")];
    for (dimension, old) in [
        ("overworld", "data"),
        ("the_nether", "DIM-1/data"),
        ("the_end", "DIM1/data"),
    ] {
        let now = Path::new("dimensions").join("minecraft").join(dimension);
        if root.ends_with(&now)
            && let Some(world) = root.ancestors().nth(3)
        {
            folders.push(world.join(old));
        }
    }
    folders
}

/// Puts `value` under `attachment` as the attachment store saves one, unless it has a value.
/// The store keeps compounds: anything else goes in one, as `value`.
fn put(attachments: &mut Compound, (namespace, name): &(JavaString, JavaString), value: Tag) {
    let empty = || Tag::Compound(Compound::new());
    if let Tag::Compound(names) = attachments.entry(namespace.clone()).or_insert_with(empty) {
        let value = match value {
            Tag::Compound(_) => value,
            other => Tag::Compound(Compound::from([("value".into(), other)])),
        };
        let kept = Compound::from([("value".into(), value)]);
        (names.entry(name.clone())).or_insert(Tag::Compound(kept));
    }
}

fn has(attachments: &Compound, (namespace, name): &(JavaString, JavaString)) -> bool {
    matches!(attachments.get(namespace), Some(Tag::Compound(names)) if names.contains_key(name))
}

impl Rules {
    fn saved_data(&self, root: &Path, attachments: &mut Compound) {
        let missing: Vec<_> = (self.files.iter())
            .filter(|(_, attachment)| !has(attachments, attachment))
            .collect();
        if missing.is_empty() {
            return;
        }
        let folders = data_folders(root);
        // Two versions of a mod may have left a file each: the newer one's counts.
        let mut newest: HashMap<&(JavaString, JavaString), (i32, Tag)> = HashMap::new();
        for (file, attachment) in missing {
            for path in folders.iter().map(|folder| folder.join(format!("{file}.dat"))) {
                let mut saved = match try_read_dat(&path) {
                    Ok(saved) => saved,
                    Err(DatIssue::Missing) => continue,
                    Err(DatIssue::Unreadable(why)) => {
                        log::error!("{}: a mod's old data can't be read: {why}", path.display());
                        continue;
                    }
                };
                let version = match saved.get("DataVersion") {
                    Some(Tag::Int(version)) => *version,
                    _ => 1343,
                };
                let data = match &mut saved {
                    Tag::Compound(root) => root.remove(&"data".into()),
                    _ => None,
                };
                let Some(data) = data else {
                    continue;
                };
                if newest.get(attachment).is_none_or(|(other, _)| version > *other) {
                    newest.insert(attachment, (version, data));
                }
                break;
            }
        }
        for (attachment, (version, mut data)) in newest {
            datafix::upgrade_item_stacks(version, &mut data);
            put(attachments, attachment, data);
        }
    }

    fn java_attachments(&self, holder: &mut Compound) {
        if self.java.is_empty() {
            return;
        }
        for key in JAVA_ATTACHMENTS {
            let Some(Tag::Compound(saved)) = holder.get_mut(&key.into()) else {
                continue;
            };
            let taken: Vec<_> = (self.java.iter())
                .filter_map(|(id, attachment)| Some((attachment, saved.remove(id)?)))
                .collect();
            let done = saved.is_empty();
            for (attachment, value) in taken {
                let empty = || Tag::Compound(Compound::new());
                let own = holder.entry(ATTACHMENTS_KEY.into()).or_insert_with(empty);
                if let Tag::Compound(own) = own {
                    put(own, attachment, value);
                }
            }
            if done {
                holder.remove(&key.into());
            }
        }
    }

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
            let files = file.saved_data.iter();
            (rules.files).extend(files.filter_map(|(file, id)| Some((file.clone(), split(id)?))));
            let java = file.java_attachments.iter();
            (rules.java).extend(java.filter_map(|id| Some((id.as_str().into(), split(id)?))));
        }
        rules
    }

    fn entity_data(&self, chunk: &mut Tag) {
        if self.entities.is_empty() && self.java.is_empty() {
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
        self.java_attachments(saved);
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
            // As the attachment store saves a value: under `value`, beside its policies
            let kept = Compound::from([("value".into(), Tag::Compound(taken))]);
            (names.entry(self.name.clone())).or_insert(Tag::Compound(kept));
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
                {id: "ruby:golem", Mood: 5, "horizon:attachments": {ruby: {java: {value: {Mood: 4}}}}}]}"#,
        );
        rules().entity_data(&mut chunk);
        assert_eq!(
            chunk,
            snbt(
                r#"{Entities: [
                    {id: "ruby:golem", Health: 9.0f,
                     "horizon:attachments": {other: {a: {}}, ruby: {java: {value: {Mood: 3, Rank: "old"}}}}},
                    {id: "minecraft:pig", Mood: 1,
                     Passengers: [{id: "ruby:golem", "horizon:attachments": {ruby: {java: {value: {Mood: 7}}}}}]},
                    {id: "ruby:golem", "horizon:attachments": {ruby: {java: {value: {Mood: 4}}}}}]}"#
            )
        );
    }

    fn java() -> Rules {
        let file: WorldImport = serde_json::from_str(
            r#"{"saved_data": {"ruby_market": "ruby:market", "ruby/market": "ruby:market"},
                "java_attachments": ["ruby:rank", "ruby:bag"]}"#,
        )
        .unwrap();
        Rules::new([&file])
    }

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        crate::save::write_dat(&path, snbt(text)).unwrap();
    }

    /// The file is where a 1.21 world has it, its items are upgraded, and it is read once.
    #[test]
    fn a_java_mods_file_reaches_the_level_once_with_its_items_upgraded() {
        let world = tempfile::tempdir().unwrap();
        let root = world.path().join("dimensions/minecraft/overworld");
        write(
            world.path().join("data/ruby_market.dat"),
            r#"{DataVersion: 3465, data: {day: 14, sold: [{id: "minecraft:grass", Count: 3b}]}}"#,
        );
        let mut level = Compound::new();
        java().saved_data(&root, &mut level);
        let expected = snbt(
            r#"{ruby: {market: {value: {day: 14, sold: [{id: "minecraft:short_grass", count: 3}]}}}}"#,
        );
        assert_eq!(Tag::Compound(level.clone()), expected);

        // Written later by a newer version of the mod: the level has its own by now.
        write(
            root.join("data/ruby/market.dat"),
            r#"{DataVersion: 4900, data: {day: 20}}"#,
        );
        java().saved_data(&root, &mut level);
        assert_eq!(Tag::Compound(level), expected);
        let mut fresh = Compound::new();
        java().saved_data(&root, &mut fresh);
        assert_eq!(
            Tag::Compound(fresh),
            snbt("{ruby: {market: {value: {day: 20}}}}"),
            "the newer file counts"
        );
        // Another level of that world has none of it.
        let mut nether = Compound::new();
        java().saved_data(&world.path().join("dimensions/minecraft/the_nether"), &mut nether);
        assert!(nether.is_empty());
    }

    #[test]
    fn a_java_loaders_attachments_reach_the_mods_own_and_others_stay() {
        let mut player = snbt(
            r#"{Health: 20f, "fabric:attachments": {"ruby:rank": 3, "other:x": 1b, "ruby:bag": {n: 2}}}"#,
        );
        let Tag::Compound(saved) = &mut player else {
            unreachable!()
        };
        java().java_attachments(saved);
        assert_eq!(
            player,
            snbt(
                r#"{Health: 20f, "fabric:attachments": {"other:x": 1b},
                    "horizon:attachments": {ruby: {rank: {value: {value: 3}}, bag: {value: {n: 2}}}}}"#
            )
        );
    }

    /// What a mod does with it: the entity's attachments are loaded and its own type reads them.
    #[test]
    fn a_mod_reads_the_taken_fields_through_its_attachment_type() {
        use horizon_mod_runtime::attachments::{AttachmentCodec, AttachmentType, Attachments, Holder};
        static JAVA: AttachmentType<Compound> = AttachmentType {
            namespace: "ruby",
            name: "java",
            default: Compound::new,
            codec: Some(AttachmentCodec {
                encode: |data| Ok(data.clone()),
                decode: |data| Ok(data.clone()),
            }),
            copy_on_death: false,
            sync: false,
        };
        let mut chunk = snbt(r#"{Entities: [{id: "ruby:golem", Mood: 3}]}"#);
        rules().entity_data(&mut chunk);
        let Some(Tag::List(entities)) = chunk.get("Entities") else {
            panic!("the entities stay");
        };
        let Some(Tag::Compound(saved)) = entities[0].get(ATTACHMENTS_KEY) else {
            panic!("the golem has attachments");
        };
        let mut golem = Attachments::from_nbt(saved.clone());
        let read = JAVA.get_existing(&mut golem, Holder::Entity(1)).unwrap();
        assert_eq!(read, Some(Compound::from([("Mood".into(), Tag::Int(3))])));
    }
}
