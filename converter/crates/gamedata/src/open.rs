//! Opens an install: its plugins and its files, those in archives and those beside them.

use fnv_esm::Plugin;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod schemas {
    include!(concat!(env!("OUT_DIR"), "/schemas.rs"));
}

pub struct Game {
    pub(crate) data: PathBuf,
    pub(crate) plugins: Vec<Plugin>,
    pub(crate) records: fnv_esm::Schema,
    pub(crate) meshes: fnv_nif::Schema,
    pub(crate) files: Arc<fnv_vfs::Vfs>,
}

/// Whether a file of this name in the Data folder is a plugin that is read: the game itself or one of its add-ons.
pub fn is_plugin(name: &str) -> bool {
    fnv_vfs::DEFAULT_PLUGINS.iter().any(|p| p.eq_ignore_ascii_case(name))
}

/// Whether a file of this name, in lower case, is one of the game's own archives.
pub fn is_archive(name: &str) -> bool {
    name.ends_with(".bsa") && fnv_vfs::is_game_archive(name)
}

impl Game {
    /// The game and those of its add-ons that are there. `install` is the folder with `Data` in it.
    pub fn open(install: &Path) -> Result<Game, Box<dyn Error>> {
        Game::open_plugins(install, usize::MAX)
    }

    /// Without its add-ons.
    pub fn open_base(install: &Path) -> Result<Game, Box<dyn Error>> {
        Game::open_plugins(install, 1)
    }

    fn open_plugins(install: &Path, most: usize) -> Result<Game, Box<dyn Error>> {
        let data = install.join("Data");
        let [game, ..] = fnv_vfs::DEFAULT_PLUGINS;
        let names: Vec<&str> = fnv_vfs::DEFAULT_PLUGINS.into_iter().take(most).filter(|n| data.join(n).is_file()).collect();
        if names.first() != Some(&game) {
            return Err(format!("{game} not found in {}", data.display()).into());
        }
        let plugins = names.iter().map(|n| Plugin::open(data.join(n))).collect::<Result<Vec<_>, _>>()?;
        let files = Arc::new(fnv_vfs::Vfs::open_for_plugins(&data, &names)?);
        let (records, meshes) = read_schemas()?;
        Ok(Game { data, plugins, records, meshes, files })
    }

    /// The Data folder.
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// Names of the plugins read, in their order.
    pub fn plugins(&self) -> Vec<&str> {
        self.plugins.iter().map(|p| p.name.as_str()).collect()
    }

    /// Archives that could not be opened, and why.
    pub fn skipped(&self) -> Vec<String> {
        self.files.skipped_lines()
    }

    pub fn exists(&self, path: &str) -> bool {
        self.files.exists(path)
    }

    pub fn bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        self.files.read(path).ok_or("not in the game")?.map_err(|e| e.to_string())
    }

    /// The first `most` bytes of a file.
    pub fn first_bytes(&self, path: &str, most: usize) -> Result<Vec<u8>, String> {
        self.files.read_prefix(path, most).map_err(|e| e.to_string())
    }

    /// Paths of the files that `wanted` says yes to.
    pub fn files(&self, wanted: impl Fn(&str) -> bool) -> Vec<String> {
        self.files.paths(wanted)
    }
}

fn read_schemas() -> Result<(fnv_esm::Schema, fnv_nif::Schema), Box<dyn Error>> {
    let mut records = fnv_esm::Schema::default();
    for (name, text) in schemas::RECORDS {
        records.merge_str(text, name)?;
    }
    records.validate()?;
    Ok((records, fnv_nif::Schema::from_strs(schemas::MESHES)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_formats_are_described() {
        read_schemas().unwrap();
        assert!(schemas::RECORDS.len() >= 10 && schemas::MESHES.len() >= 5);
    }

    #[test]
    fn a_folder_without_the_game_is_refused() {
        let e = Game::open(Path::new("no such folder")).err().unwrap().to_string();
        assert!(e.starts_with("FalloutNV.esm not found in"), "{e}");
    }

    #[test]
    fn files_of_the_game_are_known_by_name() {
        assert!(is_plugin("falloutnv.esm") && !is_plugin("mine.esp"));
        assert!(is_archive("fallout - meshes.bsa") && !is_archive("mine.bsa") && !is_archive("falloutnv.esm"));
    }
}
