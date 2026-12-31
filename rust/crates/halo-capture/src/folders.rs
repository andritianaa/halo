//! Where Halo saves its files: three folders in `Documents\\Halo`.

use std::path::{Path, PathBuf};

use halo_core::i18n::{Lang, t};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    /// Screenshots and screen recordings.
    pub captures: PathBuf,
    pub audio: PathBuf,
    /// Resized and converted images.
    pub images: PathBuf,
}

impl Folders {
    pub fn new(lang: Lang) -> Self {
        Self::inside(&halo_platform::folders::documents().join("Halo"), lang)
    }

    fn inside(root: &Path, lang: Lang) -> Self {
        let folder = |key| {
            // A folder made in another language is kept: changing the language must not split the files.
            let known = Lang::ALL.iter().map(|&other| root.join(t(other, key))).find(|path| path.is_dir());
            let named = root.join(t(lang, key));
            if named.is_dir() { named } else { known.unwrap_or(named) }
        };
        Self { captures: folder("folder.captures"), audio: folder("folder.audio"), images: folder("folder.images") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_folders_named_in_the_language() {
        let root = tempfile::tempdir().unwrap();
        let folders = Folders::inside(root.path(), Lang::Fr);
        assert_eq!(folders.captures, root.path().join("Captures"));
        assert_eq!(folders.audio, root.path().join("Enregistrements audio"));
        assert_eq!(folders.images, root.path().join("Images"));
    }

    #[test]
    fn another_language_keeps_the_existing_folder() {
        let root = tempfile::tempdir().unwrap();
        let french = Folders::inside(root.path(), Lang::Fr);
        std::fs::create_dir_all(&french.audio).unwrap();
        let german = Folders::inside(root.path(), Lang::De);
        assert_eq!(german.audio, french.audio);
        assert_eq!(german.images, root.path().join("Bilder"));
    }

    #[test]
    fn no_language_mixes_two_folders() {
        for key in ["folder.captures", "folder.audio", "folder.images"] {
            for other in ["folder.captures", "folder.audio", "folder.images"] {
                for (a, b) in Lang::ALL.iter().flat_map(|a| Lang::ALL.iter().map(move |b| (*a, *b))) {
                    assert!(key == other || t(a, key) != t(b, other), "{key} {a:?} = {other} {b:?}");
                }
            }
            assert_ne!(t(Lang::En, key), key);
        }
    }

    #[test]
    fn the_real_folders_are_in_documents() {
        let folders = Folders::new(Lang::En);
        assert!(folders.captures.is_absolute());
        assert!(folders.captures.parent().unwrap().ends_with("Halo"));
    }
}
