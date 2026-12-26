//! Finds the mod that dresses the game's start (`horizon_client::boot_brand`), before the window
//! opens and any mod runs.
use super::mods::ModsState;
use horizon_assets::resource_source::ResourceSource;
use horizon_client::boot_brand::{self, BootBrand};
use std::path::Path;

fn files(package: &Path) -> Option<ResourceSource> {
    if package.is_dir() {
        return Some(ResourceSource::directory(package.to_owned()));
    }
    let zip = horizon_assets::zip::Zip::open_exact(package).ok()?;
    Some(ResourceSource::opened_archive(zip))
}

/// The brand of the last of `packages` (id and path, in load order) that has one: a modpack's own
/// mod loads after what it depends on. A wrong file is logged and passed over.
fn find<'a>(
    packages: impl DoubleEndedIterator<Item = (&'a str, &'a Path)>,
) -> Option<BootBrand> {
    packages.rev().find_map(|(id, path)| {
        let source = files(path)?;
        BootBrand::read(&source, id)?
            .inspect_err(|e| log::warn!("Horizon: boot.json of {id} is ignored: {e}"))
            .ok()
    })
}

/// Installs the brand of the mods that are on, if one has any.
pub(super) fn install(mods: &ModsState, disabled: &std::collections::BTreeSet<String>) {
    let native = (mods.native.packages().iter())
        .map(|package| (package.manifest.id.as_str(), package.path.as_path()));
    let content = (mods.selected.iter())
        .map(|package| (package.package.manifest.id.as_str(), package.path.as_path()));
    let on = native
        .chain(content)
        .filter(|(id, _)| !disabled.contains(*id));
    if let Some(brand) = find(on) {
        boot_brand::install(brand);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_mod_with_a_good_boot_file_is_the_brand() {
        let dir = tempfile::tempdir().unwrap();
        let package = |id: &str, boot: Option<&str>| {
            let path = dir.path().join(id);
            std::fs::create_dir_all(path.join("assets").join(id)).unwrap();
            if let Some(boot) = boot {
                std::fs::write(path.join("assets").join(id).join("boot.json"), boot).unwrap();
            }
            path
        };
        let titled = |title: &str| format!(r##"{{"background": "#000000", "title": "{title}"}}"##);
        let packages = [
            ("base", package("base", Some(&titled("Base")))),
            ("pack", package("pack", Some(&titled("Pack")))),
            ("wrong", package("wrong", Some("{}"))),
            ("plain", package("plain", None)),
        ];
        let title = |n: usize| {
            let packages = packages[..n].iter().map(|(id, path)| (*id, path.as_path()));
            find(packages).and_then(|brand| brand.title)
        };
        assert_eq!(title(4).as_deref(), Some("Pack"));
        assert_eq!(title(1).as_deref(), Some("Base"));
        assert_eq!(title(0), None);
    }
}
