//! Ids mods gave a new name, applied to what an older version saved before its fixes run: an id that became
//! vanilla's is then fixed as vanilla's. [`super::update`] is the one place every upgrade goes through (a whole
//! world's files, a chunk read alone, players, saved data, advancements, statistics).
use horizon_core::nbt::{JavaString, Tag};
use std::{collections::BTreeMap, collections::HashMap, sync::OnceLock};

/// The new names of ids saved before one DataVersion.
pub struct Renames {
    before: i32,
    /// `namespace:` of every old id, to pass over most strings without hashing them.
    namespaces: Vec<JavaString>,
    ids: HashMap<JavaString, JavaString>,
}

static RENAMES: OnceLock<Vec<Renames>> = OnceLock::new();

/// Sets the loaded mods' renames, once, before any world opens (false when they already were).
pub fn install(renames: Vec<Renames>) -> bool {
    RENAMES.set(renames).is_ok()
}

/// Renames in `data`, saved at `version`. Free when no mod renamed anything.
pub(super) fn apply(data: &mut Tag, version: i32) {
    for renames in RENAMES.get().into_iter().flatten() {
        renames.apply(data, version);
    }
}

impl Renames {
    /// `ids`, old to new, in what was saved before DataVersion `before`.
    pub fn new(before: i32, ids: &BTreeMap<String, String>) -> Self {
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

    fn apply(&self, data: &mut Tag, version: i32) {
        if version < self.before {
            self.walk(data);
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

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::nbt::parse_snbt;

    fn snbt(text: &str) -> Tag {
        parse_snbt(text).unwrap().0
    }

    fn renames() -> Renames {
        let ids = [
            ("ruby:icicle", "minecraft:icicle"),
            ("ruby:old_edge", "ruby:edge"),
        ];
        Renames::new(5122, &ids.map(|(a, b)| (a.into(), b.into())).into())
    }

    /// Block names, item ids and the keys of enchantments follow; other text does not.
    #[test]
    fn older_data_gets_the_new_ids_wherever_they_are_saved() {
        let mut chunk = snbt(
            r#"{palette: [{Name: "ruby:icicle", Properties: {hanging: "true"}}, {Name: "ruby:ore"}],
                Items: [{id: "ruby:icicle", components: {enchantments: {"ruby:old_edge": 2}}}],
                note: "ruby:icicle is cold"}"#,
        );
        let current = chunk.clone();
        renames().apply(&mut chunk, 5122);
        assert_eq!(chunk, current, "data of that DataVersion is not looked through");
        renames().apply(&mut chunk, 3955);
        assert_eq!(
            chunk,
            snbt(
                r#"{palette: [{Name: "minecraft:icicle", Properties: {hanging: "true"}}, {Name: "ruby:ore"}],
                    Items: [{id: "minecraft:icicle", components: {enchantments: {"ruby:edge": 2}}}],
                    note: "ruby:icicle is cold"}"#
            )
        );
    }

    /// Through the call that upgrades a whole world's region files and the one for a chunk read alone.
    #[test]
    fn a_chunk_upgrade_applies_the_installed_renames() {
        install(vec![renames()]);
        let mut chunk = snbt(
            r#"{DataVersion: 3955, Status: "minecraft:full", xPos: 0, zPos: 0, yPos: -4,
                sections: [{Y: 0b, block_states: {palette: [{Name: "ruby:icicle"}]}}]}"#,
        );
        super::super::update_chunk(&mut chunk, "minecraft:overworld", Some("minecraft:noise"));
        let text = format!("{chunk:?}");
        let old = format!("{:?}", JavaString::from("ruby:icicle"));
        let new = format!("{:?}", JavaString::from("minecraft:icicle"));
        assert!(text.contains(&new) && !text.contains(&old), "{text}");
    }
}
