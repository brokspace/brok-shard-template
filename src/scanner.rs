//! The shard's actual work: finding TODO / FIXME / HACK markers.
//!
//! Keep your domain logic in plain, synchronous, unit-tested functions like
//! these; `main.rs` only wires them to the bus.

use std::fs::{File, Metadata};
use std::io::Read as _;
use std::path::{Component, Path};

use crate::payload::TodoFound;

/// Markers reported by this shard.
pub const MARKERS: [&str; 3] = ["TODO", "FIXME", "HACK"];

/// Files larger than this are skipped.
pub const MAX_FILE_BYTES: u64 = 256 * 1024;

/// Longest note text kept per marker.
const MAX_TEXT_CHARS: usize = 200;

/// A marker found in a text, before it is tied to a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// 1-based line number.
    pub line: u32,
    /// `TODO`, `FIXME` or `HACK`.
    pub marker: &'static str,
    /// The note following the marker.
    pub text: String,
}

/// Finds the first marker of each line. Markers must be whole words, so
/// `TODOS` or `fixme_count` do not match.
pub fn scan(text: &str) -> Vec<Marker> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let (start, marker) = first_marker(line)?;
            let note = line[start + marker.len()..].trim_start_matches([':', ' ', '\t', '-', '(', ')']).trim_end();
            Some(Marker {
                line: u32::try_from(index + 1).unwrap_or(u32::MAX),
                marker,
                text: note.chars().take(MAX_TEXT_CHARS).collect(),
            })
        })
        .collect()
}

fn first_marker(line: &str) -> Option<(usize, &'static str)> {
    MARKERS
        .iter()
        .flat_map(|marker| line.match_indices(marker).map(move |(i, _)| (i, *marker)))
        .filter(|(i, marker)| {
            let before = line[..*i].chars().next_back();
            let after = line[i + marker.len()..].chars().next();
            !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char)
        })
        .min_by_key(|(i, _)| *i)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Scans a workspace file given its workspace relative path.
///
/// Returns nothing for paths escaping the workspace, missing files, files
/// over [`MAX_FILE_BYTES`], binary files, and files that are, or lie in a
/// folder that is, a symbolic link: a repository can commit a link that names
/// a file outside the workspace, and a scan must not publish what is in it.
pub fn scan_file(root: &Path, relative: &str) -> std::io::Result<Vec<TodoFound>> {
    let rel = Path::new(relative);
    if rel.is_absolute() || rel.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Ok(Vec::new());
    }
    let file = match open_without_links(root, rel) {
        Ok(Some(file)) => file,
        Ok(None) => return Ok(Vec::new()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    if !file.metadata()?.is_file() {
        return Ok(Vec::new());
    }
    // Read one byte more than the limit: a file that grew since it was looked at is skipped as well.
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES || bytes.iter().take(8192).any(|&b| b == 0) {
        return Ok(Vec::new()); // too big, or binary
    }
    Ok(scan(&String::from_utf8_lossy(&bytes))
        .into_iter()
        .map(|m| TodoFound { path: relative.to_owned(), line: m.line, marker: m.marker.to_owned(), text: m.text })
        .collect())
}

/// What is at `relative` under `root`, or `None` when it or a folder on the way to it is a symbolic link (on
/// Windows, also a junction). `root` itself is not checked: a workspace opened through a link works.
fn metadata_without_links(root: &Path, relative: &Path) -> std::io::Result<Option<Metadata>> {
    let mut at = root.to_path_buf();
    let mut found = None;
    for component in relative.components() {
        let Component::Normal(part) = component else { continue };
        // Windows reads `a:b` as a stream of `a` and drops trailing dots and spaces: not a name a scan should follow.
        if cfg!(windows) && (part.to_string_lossy().contains(':') || part.to_string_lossy().ends_with(['.', ' '])) {
            return Ok(None);
        }
        at.push(part);
        let metadata = std::fs::symlink_metadata(&at)?;
        if metadata.file_type().is_symlink() {
            return Ok(None);
        }
        found = Some(metadata);
    }
    Ok(found)
}

/// Opens the regular file at `relative` under `root` for reading, following no link. What was opened is compared with
/// what is at the path afterwards, so a file that a checkout replaces by a link between the look and the open is not
/// read through it. `None` for a link, a folder or any other kind of file (a pipe would block).
fn open_without_links(root: &Path, relative: &Path) -> std::io::Result<Option<File>> {
    // Editors save by replacing the file: look again before giving up.
    for _ in 0..3 {
        let Some(before) = metadata_without_links(root, relative)? else { return Ok(None) };
        if !before.is_file() {
            return Ok(None);
        }
        let file = File::open(root.join(relative))?;
        match metadata_without_links(root, relative)? {
            Some(after) if same_file(&file.metadata()?, &after) => return Ok(Some(file)),
            Some(_) => {}
            None => return Ok(None),
        }
    }
    Ok(None)
}

#[cfg(unix)]
fn same_file(a: &Metadata, b: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

/// The standard library has no file id for Windows yet; the time of creation tells another file apart.
#[cfg(windows)]
fn same_file(a: &Metadata, b: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    b.is_file() && a.creation_time() == b.creation_time()
}

#[cfg(not(any(unix, windows)))]
fn same_file(_: &Metadata, b: &Metadata) -> bool {
    b.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_markers_with_notes() {
        let src = "fn a() {}\n// TODO: handle errors\n/* FIXME(alice) - leaks */\n# HACK\n";
        let found = scan(src);
        assert_eq!(
            found,
            vec![
                Marker { line: 2, marker: "TODO", text: "handle errors".into() },
                Marker { line: 3, marker: "FIXME", text: "alice) - leaks */".into() },
                Marker { line: 4, marker: "HACK", text: String::new() },
            ]
        );
    }

    #[test]
    fn requires_whole_words() {
        assert!(scan("let TODOS = 1; let fixme_count = 2; HACKY();").is_empty());
    }

    #[test]
    fn reports_the_first_marker_of_a_line() {
        let found = scan("x // FIXME then TODO");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].marker, "FIXME");
    }

    #[test]
    fn scans_workspace_files_safely() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/lib.rs"), "// TODO: test me\n").unwrap();
        std::fs::write(dir.path().join("blob.bin"), b"TODO\0binary").unwrap();
        std::fs::write(dir.path().join("big.txt"), "TODO\n".repeat(60_000)).unwrap();

        let found = scan_file(dir.path(), "src/lib.rs").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].path.as_str(), found[0].line), ("src/lib.rs", 1));

        assert!(scan_file(dir.path(), "blob.bin").unwrap().is_empty());
        assert!(scan_file(dir.path(), "big.txt").unwrap().is_empty());
        assert!(scan_file(dir.path(), "missing.rs").unwrap().is_empty());
        assert!(scan_file(dir.path(), "../outside.rs").unwrap().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn follows_no_symbolic_link() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("workspace");
        let outside = dir.path().join("outside");
        for folder in [root.join("docs"), root.join("real"), outside.clone()] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(outside.join("private.txt"), "line\n// TODO: from outside\n").unwrap();
        std::fs::write(root.join(".env"), "# TODO: my untracked file\n").unwrap();
        std::fs::write(root.join("real/own.rs"), "// TODO: mine\n").unwrap();
        symlink("../../outside/private.txt", root.join("docs/notes.txt")).unwrap(); // a file outside
        symlink("../.env", root.join("docs/env.txt")).unwrap(); // a file inside, not the repository's
        symlink("real/own.rs", root.join("alias.rs")).unwrap(); // even one that stays inside
        symlink("../outside", root.join("docs/folder")).unwrap(); // a folder outside
        symlink("real", root.join("alias")).unwrap(); // a folder inside
        symlink("nowhere", root.join("broken")).unwrap();

        assert_eq!(scan_file(&root, "real/own.rs").unwrap().len(), 1, "a file of the workspace is scanned");
        assert_eq!(scan_file(&root, "./real/own.rs").unwrap().len(), 1);
        for path in [
            "docs/notes.txt",
            "docs/env.txt",
            "alias.rs",
            "docs/folder/private.txt",
            "alias/own.rs",
            "broken",
            "docs",
            "real",
        ] {
            assert!(scan_file(&root, path).unwrap().is_empty(), "{path}");
        }

        // The workspace itself may be reached through a link, as `/var` is on macOS.
        symlink(&root, dir.path().join("workspace-link")).unwrap();
        assert_eq!(scan_file(&dir.path().join("workspace-link"), "real/own.rs").unwrap().len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn skips_what_is_not_a_regular_file() {
        let dir = tempfile::tempdir().unwrap();
        // A pipe would block a read: it is looked at before it is opened.
        let pipe = dir.path().join("pipe");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        assert!(scan_file(dir.path(), "pipe").unwrap().is_empty());
    }
}
