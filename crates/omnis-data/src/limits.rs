//! Input limits and path rules for packs and saves (ARCHITECTURE.md §6.2). Everything that
//! reaches the loader is untrusted.

use std::path::{Component, Path};

/// Largest text file the loader reads.
pub const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// Largest character save a host reads or the engine writes (M8.5 7f, owner 2026-10-18): the
/// party's log and a full journal at their bounds, with room to spare.
pub const MAX_SAVE_BYTES: u64 = 8 * 1024 * 1024;
/// Largest total of data files in one pack.
pub const MAX_PACK_BYTES: u64 = 256 * 1024 * 1024;
/// Largest map side in tiles.
pub const MAX_MAP_SIDE: u16 = 256;
/// Largest collection in any data file.
pub const MAX_COLLECTION: usize = 65_536;
/// Largest string in any data file, in bytes.
pub const MAX_STRING_BYTES: usize = 4 * 1024;
/// Nesting allowed when parsing RON.
pub const RON_RECURSION_LIMIT: usize = 64;
/// Largest tileset detail depth (PRD §7.2: roughly 4 to 6).
pub const MAX_DETAIL_DEPTH: u8 = 8;
/// Largest visibility depth a tile may declare (PRD §7.2: an open plain reaches 20).
pub const MAX_VISIBILITY_DEPTH: u8 = 32;
/// Highest and lowest cell height, in eighths of a cell (a wall is 8): 512 wall heights each way.
pub const MAX_HEIGHT: i16 = 4096;
/// The most a ramp edge may join, in eighths of a cell: two wall heights.
pub const MAX_RAMP: i32 = 16;
/// Levels a map may have, its own among them (M8.5 step 1b).
pub const MAX_LEVELS: usize = 16;
/// Stacks an encounter may hold: the combat screen lists four.
pub const MAX_STACKS: usize = 4;
/// States an object kind may have (M8.5 step 2).
pub const MAX_STATES: usize = 16;
/// Interactions an object kind may offer.
pub const MAX_INTERACTIONS: usize = 16;
/// Requirements on one interaction.
pub const MAX_REQUIREMENTS: usize = 8;
/// Effects of one interaction.
pub const MAX_EFFECTS: usize = 16;
/// Tags on one object kind.
pub const MAX_TAGS: usize = 32;
/// Tallest object, in eighths of a cell: four wall heights.
pub const MAX_OBJECT_HEIGHT: u8 = 32;
/// Item stacks a container may hold.
pub const MAX_CAPACITY: u16 = 64;
/// Objects one cell may hold, spills from its neighbours included.
pub const MAX_OBJECTS_PER_CELL: usize = 16;
/// Lore one cell may hold.
pub const MAX_LORE_PER_CELL: usize = 16;
/// Most hooks a kind of object declares.
pub const MAX_HOOKS_PER_KIND: usize = 16;
/// Most hooks one placement declares.
pub const MAX_HOOKS_PER_PLACEMENT: usize = 4;
/// Most hooks a bare cell holds.
pub const MAX_HOOKS_PER_CELL: usize = 4;
/// Most hooks an item, a condition or a feature declares.
pub const MAX_HOOKS_PER_BEARER: usize = 4;
/// Most things one hook does.
pub const MAX_HOOK_EFFECTS: usize = 8;
/// Objects one map may place.
pub const MAX_OBJECTS_PER_MAP: usize = 4096;
/// Item stacks in one pile on the ground.
pub const MAX_PILE_STACKS: usize = 32;
/// Entries in one loot table.
pub const MAX_LOOT_ENTRIES: usize = 64;
/// Draws a loot table makes for one individual.
pub const MAX_LOOT_PICKS: u8 = 8;
/// Highest difficulty an object's check may set (the SRD's nearly impossible).
pub const MAX_CHECK_DC: u8 = 30;
/// Most spells one trap names as disarming it.
pub const MAX_DISARM_SPELLS: usize = 8;
/// Farthest a sensing ray may reach, in tiles (PRD §7.2: a spyglass to a long range).
pub const MAX_SENSE_RANGE: u8 = 64;
/// Image extensions a pack may reference.
pub const IMAGE_EXTENSIONS: [&str; 1] = ["png"];

/// Why a pack-relative path was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathFault {
    /// Empty path.
    Empty,
    /// Starts with a root or a drive prefix.
    Absolute,
    /// Contains a `..` or `.` component.
    Traversal,
    /// Contains a byte outside `[A-Za-z0-9._/-]`.
    Character,
    /// The extension is not on the whitelist.
    Extension,
}

impl PathFault {
    /// A short reason for an error message.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            PathFault::Empty => "path is empty",
            PathFault::Absolute => "path must be relative to the pack",
            PathFault::Traversal => "path must not contain '.' or '..' components",
            PathFault::Character => "path may only use letters, digits, '.', '_', '-', and '/'",
            PathFault::Extension => "file type is not allowed",
        }
    }
}

/// Check a pack-relative asset path: relative, no traversal, plain characters, allowed
/// extension. Symlinks are refused separately when the file is opened.
pub fn check_asset_path(path: &str, extensions: &[&str]) -> Result<(), PathFault> {
    if path.is_empty() {
        return Err(PathFault::Empty);
    }
    if !path
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
    {
        return Err(PathFault::Character);
    }
    let p = Path::new(path);
    for component in p.components() {
        match component {
            Component::Normal(_) => {}
            Component::RootDir | Component::Prefix(_) => return Err(PathFault::Absolute),
            Component::CurDir | Component::ParentDir => return Err(PathFault::Traversal),
        }
    }
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !extensions.contains(&ext) {
        return Err(PathFault::Extension);
    }
    Ok(())
}

/// Whether `s` fits the per-string limit.
#[must_use]
pub fn string_fits(s: &str) -> bool {
    s.len() <= MAX_STRING_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_paths_are_confined_to_the_pack() {
        let png = &IMAGE_EXTENSIONS;
        assert_eq!(check_asset_path("assets/tilesets/a/wall.png", png), Ok(()));
        assert_eq!(check_asset_path("", png), Err(PathFault::Empty));
        assert_eq!(
            check_asset_path("/etc/passwd.png", png),
            Err(PathFault::Absolute)
        );
        assert_eq!(check_asset_path("../x.png", png), Err(PathFault::Traversal));
        assert_eq!(
            check_asset_path("a/../x.png", png),
            Err(PathFault::Traversal)
        );
        assert_eq!(check_asset_path("./x.png", png), Err(PathFault::Traversal));
        assert_eq!(check_asset_path("a/x.exe", png), Err(PathFault::Extension));
        assert_eq!(check_asset_path("a/x", png), Err(PathFault::Extension));
        assert_eq!(check_asset_path("a b.png", png), Err(PathFault::Character));
        assert_eq!(check_asset_path("a\\b.png", png), Err(PathFault::Character));
    }
}
