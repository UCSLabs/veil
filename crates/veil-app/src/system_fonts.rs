//! Finding a UI font and an emoji font on Linux, where each distribution keeps fonts in its
//! own folders.
//!
//! Purpose: Fedora, for one, has neither of the fixed paths in `theme.rs`, and a missing UI font
//! stops Veil from opening. This searches the standard font folders for a common sans font,
//! and for an emoji font for chat.
//!
//! Invariants:
//! - Runs only on Linux and similar systems, and only when the fixed paths found nothing.
//! - Reads only known file names under absolute font folders: a relative `XDG_*` entry is
//!   ignored, as the XDG specification requires, so the working directory is never searched.
//! - The search is bounded in depth and entries, so a link loop or huge folder cannot hang
//!   start-up.
//! - A file must start like a font: egui panics on data it cannot parse.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// Regular sans fonts egui can draw, best first. Collections (`.ttc`) are left out.
pub const UI_FONT_FILES: &[&str] = &[
    "DejaVuSans.ttf",
    "NotoSans-Regular.ttf",
    "NotoSans[wght].ttf",
    "AdwaitaSans-Regular.ttf",
    "LiberationSans-Regular.ttf",
];
/// Emoji fonts, best first: colour (CBDT, COLR), then one-colour.
pub const EMOJI_FONT_FILES: &[&str] = &[
    "NotoColorEmoji.ttf",
    "Twemoji.Mozilla.ttf",
    "TwemojiMozilla.ttf",
    "NotoEmoji-Regular.ttf",
    "NotoEmoji[wght].ttf",
];
/// Hebrew UI fallback fonts, best first (probed on Linux XDG folders when fixed OS paths miss).
pub const HEBREW_FONT_FILES: &[&str] = &[
    "NotoSansHebrew-Regular.ttf",
    "NotoSansHebrew-Bold.ttf",
    "NotoSansHebrew[wdth,wght].ttf",
    "NotoSansHebrew[wght].ttf",
    "NotoSerifHebrew-Regular.ttf",
    "FreeSans.ttf",
    "DejaVuSans.ttf",
];
const HEBREW_LETTERS: &str = "אבגדהוזחטיךכלםמןנסעףפץצקרשת";
const MAX_DEPTH: usize = 6;
const MAX_ENTRIES: usize = 50_000;

/// The contents of the best of `files` (file names, best first) in the system's font
/// folders, if there is one.
pub fn find_font(files: &[&str]) -> Option<Vec<u8>> {
    find_font_matching(files, |_| true)
}

/// Finds the best valid Hebrew font in the system's XDG font folders on Linux/Unix.
pub fn find_hebrew_font() -> Option<Vec<u8>> {
    find_font_matching(HEBREW_FONT_FILES, has_all_hebrew_letters)
}

fn find_font_matching(files: &[&str], predicate: impl Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
    if !cfg!(all(unix, not(target_os = "macos"))) {
        return None;
    }
    let var = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let roots = font_roots(var("XDG_DATA_DIRS"), var("XDG_DATA_HOME"), var("HOME"));
    candidates(&roots, files)
        .iter()
        .find_map(|path| read_font(path).filter(|bytes| predicate(bytes)))
}

/// System font folders first, then this user's.
fn font_roots(
    data_dirs: Option<OsString>,
    data_home: Option<OsString>,
    home: Option<OsString>,
) -> Vec<PathBuf> {
    let home = home.map(PathBuf::from).filter(|path| path.has_root());
    let mut bases: Vec<PathBuf> = data_dirs
        .map(|dirs| std::env::split_paths(&dirs).collect())
        .unwrap_or_default();
    // Always included: a launcher can replace XDG_DATA_DIRS and leave these out.
    bases.extend(["/usr/local/share", "/usr/share"].map(PathBuf::from));
    let data_home = data_home.map(PathBuf::from).filter(|path| path.has_root());
    bases.extend(data_home.or_else(|| home.as_ref().map(|h| h.join(".local").join("share"))));
    let mut roots: Vec<PathBuf> = bases
        .into_iter()
        .filter(|base| base.has_root())
        .map(|base| base.join("fonts"))
        .collect();
    roots.extend(home.map(|h| h.join(".fonts")));
    let mut seen = HashSet::new();
    roots.retain(|root| seen.insert(root.clone()));
    roots
}

/// Every one of `files` under `roots`, best first.
fn candidates(roots: &[PathBuf], files: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut entries_left = MAX_ENTRIES;
    for root in roots {
        walk(root, files, 0, &mut entries_left, &mut found);
    }
    found.sort();
    found.into_iter().map(|(_, path)| path).collect()
}

fn walk(
    dir: &Path,
    files: &[&str],
    depth: usize,
    left: &mut usize,
    found: &mut Vec<(usize, PathBuf)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if *left == 0 {
            return;
        }
        *left -= 1;
        let path = entry.path();
        let name = entry.file_name();
        let rank = files.iter().position(|known| name.to_str() == Some(known));
        if let Some(rank) = rank {
            found.push((rank, path));
        } else if depth < MAX_DEPTH && path.is_dir() {
            walk(&path, files, depth + 1, left, found);
        }
    }
}

fn read_font(path: &Path) -> Option<Vec<u8>> {
    fs::read(path).ok().filter(|bytes| looks_like_font(bytes))
}

/// The four bytes that open a TrueType or OpenType file.
pub fn looks_like_font(bytes: &[u8]) -> bool {
    matches!(
        bytes.get(..4),
        Some([0, 1, 0, 0] | [b'O', b'T', b'T', b'O'] | [b't', b'r', b'u', b'e'])
    )
}

/// Validates that `bytes` is a single TrueType/OpenType font whose `cmap` table maps all 27
/// Hebrew letters (`א`–`ת`, including final forms). Rejects partial or malformed fonts.
pub fn has_all_hebrew_letters(bytes: &[u8]) -> bool {
    if !looks_like_font(bytes) {
        return false;
    }
    let Some(cmap) = sfnt_table(bytes, *b"cmap") else {
        return false;
    };
    let Some(num_subtables) = be_u16(cmap, 2).map(usize::from) else {
        return false;
    };
    for idx in 0..num_subtables {
        let Some(rec_off) = 4usize.checked_add(idx * 8) else {
            return false;
        };
        let Some(sub_off) = be_u32(cmap, rec_off + 4).map(|v| v as usize) else {
            continue;
        };
        let Some(sub) = cmap.get(sub_off..) else {
            continue;
        };
        if matches!(be_u16(sub, 0), Some(4 | 12))
            && HEBREW_LETTERS
                .chars()
                .all(|ch| cmap_glyph_id(sub, ch as u32).is_some_and(|gid| gid != 0))
        {
            return true;
        }
    }
    false
}

fn be_u16(data: &[u8], offset: usize) -> Option<u16> {
    let slice = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn be_u32(data: &[u8], offset: usize) -> Option<u32> {
    let slice = data.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn sfnt_table(bytes: &[u8], tag: [u8; 4]) -> Option<&[u8]> {
    let num_tables = be_u16(bytes, 4)? as usize;
    for idx in 0..num_tables {
        let rec = 12usize.checked_add(idx * 16)?;
        if bytes.get(rec..rec + 4)? == tag {
            let offset = be_u32(bytes, rec + 8)? as usize;
            let len = be_u32(bytes, rec + 12)? as usize;
            return bytes.get(offset..offset.checked_add(len)?);
        }
    }
    None
}

fn cmap_glyph_id(sub: &[u8], cp: u32) -> Option<u16> {
    match be_u16(sub, 0)? {
        4 => {
            if cp > u32::from(u16::MAX) {
                return None;
            }
            let c = cp as u16;
            let seg_count = (be_u16(sub, 6)? / 2) as usize;
            let end_codes_off = 14usize;
            let start_codes_off = end_codes_off + seg_count * 2 + 2;
            let id_delta_off = start_codes_off + seg_count * 2;
            let id_range_off = id_delta_off + seg_count * 2;
            for i in 0..seg_count {
                let end_code = be_u16(sub, end_codes_off + i * 2)?;
                let start_code = be_u16(sub, start_codes_off + i * 2)?;
                if c >= start_code && c <= end_code {
                    let range = be_u16(sub, id_range_off + i * 2)?;
                    let delta = be_u16(sub, id_delta_off + i * 2)?;
                    if range == 0 {
                        return Some(c.wrapping_add(delta));
                    }
                    let glyph_off = (id_range_off + i * 2)
                        + usize::from(range)
                        + usize::from(c - start_code) * 2;
                    let gid = be_u16(sub, glyph_off)?;
                    return Some(if gid == 0 { 0 } else { gid.wrapping_add(delta) });
                }
            }
            Some(0)
        }
        12 => {
            let num_groups = be_u32(sub, 12)? as usize;
            for i in 0..num_groups {
                let g = 16usize.checked_add(i * 12)?;
                let start_char = be_u32(sub, g)?;
                let end_char = be_u32(sub, g + 4)?;
                if cp >= start_char && cp <= end_char {
                    let start_gid = be_u32(sub, g + 8)?;
                    return start_gid
                        .checked_add(cp - start_char)
                        .and_then(|gid| u16::try_from(gid).ok());
                }
            }
            Some(0)
        }
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const FONT: &[u8] = &[0, 1, 0, 0, 9];

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("veil-fonts-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn finds_a_font_in_a_distribution_folder_and_prefers_the_best() {
        let dir = temp("rank");
        let noto = dir.join("google-noto-vf").join("NotoSans[wght].ttf");
        let dejavu = dir.join("dejavu-sans-fonts").join("DejaVuSans.ttf");
        put(&noto, FONT);
        put(&dejavu, FONT);
        put(&dir.join("other").join("Unknown.ttf"), FONT);
        assert_eq!(
            candidates(std::slice::from_ref(&dir), UI_FONT_FILES),
            vec![dejavu, noto]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn folders_past_the_depth_limit_are_not_searched() {
        let dir = temp("depth");
        let mut deep = dir.clone();
        for _ in 0..=MAX_DEPTH {
            deep = deep.join("d");
        }
        put(&deep.join("DejaVuSans.ttf"), FONT);
        assert!(candidates(std::slice::from_ref(&dir), UI_FONT_FILES).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_not_a_font_is_refused() {
        let dir = temp("bad");
        let bad = dir.join("DejaVuSans.ttf");
        put(&bad, b"<html>");
        assert_eq!(read_font(&bad), None);
        put(&bad, FONT);
        assert_eq!(read_font(&bad).as_deref(), Some(FONT));
        assert!(looks_like_font(b"OTTO") && looks_like_font(b"true"));
        assert!(!looks_like_font(b"ttcf"), "collections are not read");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn roots_put_the_system_first_and_ignore_relative_paths() {
        let dirs = std::env::join_paths(["/opt/share", "relative", "/usr/share"]).unwrap();
        let roots = font_roots(
            Some(dirs),
            Some("also-relative".into()),
            Some("/home/a".into()),
        );
        let expected: Vec<PathBuf> = [
            Path::new("/opt/share/fonts").to_path_buf(),
            Path::new("/usr/share/fonts").to_path_buf(),
            Path::new("/usr/local/share/fonts").to_path_buf(),
            Path::new("/home/a/.local/share").join("fonts"),
            Path::new("/home/a").join(".fonts"),
        ]
        .into_iter()
        .map(|path| path.components().collect())
        .collect();
        let roots: Vec<PathBuf> = roots
            .iter()
            .map(|path| path.components().collect())
            .collect();
        assert_eq!(roots, expected);
    }

    fn minimal_hebrew_sfnt(include_last_letter: bool) -> Vec<u8> {
        // Minimal valid TrueType SFNT containing a single format-4 `cmap` subtable.
        let end_code: u16 = if include_last_letter { 0x05EA } else { 0x05E9 };
        let seg_count_x2: u16 = 4; // [0x05D0..=end_code] + sentinel 0xFFFF
        let search_range: u16 = 4;
        let entry_selector: u16 = 1;
        let range_shift: u16 = 0;

        let mut sub = Vec::new();
        sub.extend_from_slice(&4u16.to_be_bytes()); // format
        sub.extend_from_slice(&0u16.to_be_bytes()); // length (patched below)
        sub.extend_from_slice(&0u16.to_be_bytes()); // language
        sub.extend_from_slice(&seg_count_x2.to_be_bytes());
        sub.extend_from_slice(&search_range.to_be_bytes());
        sub.extend_from_slice(&entry_selector.to_be_bytes());
        sub.extend_from_slice(&range_shift.to_be_bytes());
        sub.extend_from_slice(&end_code.to_be_bytes());
        sub.extend_from_slice(&0xFFFFu16.to_be_bytes());
        sub.extend_from_slice(&0u16.to_be_bytes()); // reservedPad
        sub.extend_from_slice(&0x05D0u16.to_be_bytes());
        sub.extend_from_slice(&0xFFFFu16.to_be_bytes());
        // idDelta: map 0x05D0..=end_code to gid >= 1, sentinel to gid 0.
        sub.extend_from_slice(&((1i16 - 0x05D0i16) as u16).to_be_bytes());
        sub.extend_from_slice(&1u16.to_be_bytes());
        sub.extend_from_slice(&0u16.to_be_bytes());
        sub.extend_from_slice(&0u16.to_be_bytes());
        let sub_len = sub.len() as u16;
        sub[2..4].copy_from_slice(&sub_len.to_be_bytes());

        let mut cmap = Vec::new();
        cmap.extend_from_slice(&0u16.to_be_bytes()); // version
        cmap.extend_from_slice(&1u16.to_be_bytes()); // numTables
        cmap.extend_from_slice(&3u16.to_be_bytes()); // platformID (Windows)
        cmap.extend_from_slice(&1u16.to_be_bytes()); // encodingID (Unicode BMP)
        cmap.extend_from_slice(&12u32.to_be_bytes()); // offset to subtable
        cmap.extend_from_slice(&sub);

        let cmap_offset: u32 = 12 + 16;
        let cmap_len = cmap.len() as u32;
        let mut ttf = Vec::new();
        ttf.extend_from_slice(&[0, 1, 0, 0]); // sfntVersion
        ttf.extend_from_slice(&1u16.to_be_bytes()); // numTables
        ttf.extend_from_slice(&16u16.to_be_bytes());
        ttf.extend_from_slice(&0u16.to_be_bytes());
        ttf.extend_from_slice(&0u16.to_be_bytes());
        ttf.extend_from_slice(b"cmap");
        ttf.extend_from_slice(&0u32.to_be_bytes()); // checkSum
        ttf.extend_from_slice(&cmap_offset.to_be_bytes());
        ttf.extend_from_slice(&cmap_len.to_be_bytes());
        ttf.extend_from_slice(&cmap);
        ttf
    }

    #[test]
    fn validates_hebrew_glyph_coverage_in_sfnt_cmap() {
        assert!(has_all_hebrew_letters(&minimal_hebrew_sfnt(true)));
        assert!(!has_all_hebrew_letters(&minimal_hebrew_sfnt(false)));
        assert!(!has_all_hebrew_letters(b"not a font"));
    }
}
