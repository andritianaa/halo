//! Base64 images inside Markdown (#133).
//!
//! A Markdown file can carry its pictures inline, as
//! `![alt](data:image/png;base64,…)`. Everything else in the editor reads
//! images from disk, so opening such a file writes each payload into the
//! library's `assets/` folder and points the block there. The Markdown file
//! keeps its base64 until the document is saved; from then on the image is an
//! ordinary asset, exported like a pasted one.
//!
//! The payload name is a hash of the bytes, so opening the same file twice
//! reuses the file already written instead of piling up copies.

use crate::vfs::PathExt as _;
use std::path::Path;

use crate::model::{Block, BlockKind};

/// Writes every inline image under `root/assets` and rewrites its `src` to the
/// library-relative path. Returns how many were written. A payload that is too
/// big, isn't an image this app can show, or doesn't decode is left alone — the
/// block then shows `图片不可用` and the file keeps its own bytes.
pub fn absorb(blocks: &mut [Block], root: &Path) -> usize {
    let mut n = 0;
    for b in blocks.iter_mut() {
        n += absorb(&mut b.children, root);
        if let BlockKind::Table(t) = &mut b.kind {
            for cell in t.rows.iter_mut().flatten() {
                n += absorb(&mut cell.blocks, root);
            }
        }
        let BlockKind::Image { src_kind, src, .. } = &mut b.kind else { continue };
        let Some((bytes, ext)) = crate::image_bytes::inline_image(src) else { continue };
        let name = format!("b64-{:016x}.{ext}", hash(&bytes));
        // The library's asset folder for its layout (`.assets`, or `assets` before real folders).
        let dir = crate::library_paths::assets_in(root);
        let path = dir.join(&name);
        if crate::vfs::create_dir_all(&dir).is_err() || !dir.fs_symlink_metadata().is_ok_and(|m| m.is_dir()) { continue; }
        let ready = match path.fs_symlink_metadata() {
            Ok(m) => m.is_file(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => crate::disk::write_atomic(&path, &bytes).is_ok(),
            _ => false,
        };
        if !ready {
            continue;
        }
        *src = format!("{}/{name}", dir.file_name().unwrap_or_default().to_string_lossy());
        *src_kind = "src".into();
        n += 1;
    }
    n
}


/// FNV-1a, 64 bit: a short, stable name for the payload. A collision only
/// costs a wrong picture, so the bar is "never happens by accident".
fn hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^ (bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    fn png(payload: &[u8]) -> String {
        format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(payload))
    }

    fn image_block(src: &str) -> Block {
        Block::new(
            BlockKind::Image { src_kind: "src".into(), src: src.into(), width: None, height: None, caption: None, crop: None, share: None },
            Default::default(),
        )
    }

    fn src_of(b: &Block) -> &str {
        match &b.kind {
            BlockKind::Image { src, .. } => src,
            _ => "",
        }
    }

    #[test]
    fn inline_images_become_assets_once() {
        let root = crate::vfs::TestDir::new("quiet-b64");
        let bytes = b"\x89PNG\r\n\x1a\npayload";
        let mut blocks = vec![image_block(&png(bytes))];

        assert_eq!(absorb(&mut blocks, &root), 1);
        let src = src_of(&blocks[0]).to_string();
        assert!(src.starts_with(".assets/b64-") && src.ends_with(".png"), "{src}");
        assert_eq!(crate::vfs::read(root.join(&src)).unwrap(), bytes);

        // Opening the file again reuses the same asset instead of a new copy.
        let mut again = vec![image_block(&png(bytes))];
        assert_eq!(absorb(&mut again, &root), 1);
        assert_eq!(src_of(&again[0]), src);
        assert_eq!(crate::vfs::read_dir(root.join(".assets")).unwrap().count(), 1);
        crate::vfs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn what_is_not_a_picture_stays_inline() {
        let root = crate::vfs::TestDir::new("quiet-b64");
        crate::vfs::create_dir_all(root.join("assets")).unwrap();
        let cases = [
            "data:image/svg+xml;base64,PHN2Zz4=".to_string(),
            "data:image/png;base64,<not base64>".to_string(),
            "data:image/png;base64,aGVsbG8=".to_string(),
            "data:image/png,notbase64".to_string(),
            "https://example.com/a.png".to_string(),
            "assets/pasted.png".to_string(),
        ];
        let mut blocks: Vec<Block> = cases.iter().map(|c| image_block(c)).collect();
        assert_eq!(absorb(&mut blocks, &root), 0);
        for (b, c) in blocks.iter().zip(&cases) {
            assert_eq!(src_of(b), c);
        }
        crate::vfs::remove_dir_all(&root).unwrap();
    }

    /// A link where the asset folder or the file would be is not written through.
    #[cfg(unix)]
    #[test]
    fn links_in_the_asset_folder_are_not_written_through() {
        let tmp = crate::vfs::TestDir::new("quiet-b64");
        let (root, outside) = (tmp.join("lib"), tmp.join("outside"));
        crate::vfs::create_dir_all(&root).unwrap();
        crate::vfs::create_dir_all(&outside).unwrap();
        let bytes = b"\x89PNG\r\n\x1a\nlinked";
        // The folder a link elsewhere.
        std::os::unix::fs::symlink(&outside, root.join(".assets")).unwrap();
        let mut blocks = vec![image_block(&png(bytes))];
        assert_eq!(absorb(&mut blocks, &root), 0);
        assert!(src_of(&blocks[0]).starts_with("data:"), "left inline");
        assert_eq!(crate::vfs::read_dir(&outside).unwrap().count(), 0, "nothing written elsewhere");
        // The file a link (to nothing yet) elsewhere.
        crate::vfs::remove_file(root.join(".assets")).unwrap();
        crate::vfs::create_dir_all(root.join(".assets")).unwrap();
        let name = format!("b64-{:016x}.png", hash(bytes));
        std::os::unix::fs::symlink(outside.join("planted.png"), root.join(".assets").join(&name)).unwrap();
        assert_eq!(absorb(&mut blocks, &root), 0);
        assert!(!outside.join("planted.png").fs_exists(), "not written through the link");
        crate::vfs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn images_inside_a_table_are_absorbed() {
        let root = crate::vfs::TestDir::new("quiet-b64");
        crate::vfs::create_dir_all(root.join("assets")).unwrap();
        let mut cell = crate::model::TableCell::empty();
        cell.blocks = vec![image_block(&png(b"\x89PNG\r\n\x1a\nin a cell"))];
        let table = crate::model::Table { markdown_widths: None, col_widths: vec![100.], header_rows: 0, header_col: false, caption: None, rows: vec![vec![cell]], nowrap: vec![] };
        let mut blocks = vec![Block::new(BlockKind::Table(table), Default::default())];
        assert_eq!(absorb(&mut blocks, &root), 1);
        crate::vfs::remove_dir_all(&root).unwrap();
    }
}
