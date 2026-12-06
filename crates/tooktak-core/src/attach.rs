//! Attachment files and the source text file. See `data-model.md` "원문".

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::model::Task;
use crate::store::write_if_changed;
use crate::{Error, slug, uid};

pub(crate) const DIR: &str = "attachments";
const SOURCE_NAME: &str = "source.txt";

/// The attachment folder of a task, relative to the store root: the folder its files are
/// already in, or `attachments/<number>-<first 8 of uid>` for a task without files. The
/// identifier keeps two devices that registered the same number apart.
pub fn dir_of(task: &Task) -> String {
    task.attachments
        .iter()
        .chain(&task.source_text)
        .find_map(|path| {
            let mut parts = path.split('/');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(DIR), Some(folder), Some(_)) => Some(format!("{DIR}/{folder}")),
                _ => None,
            }
        })
        .unwrap_or_else(|| format!("{DIR}/{:04}-{}", task.id, uid::short(&task.uid)))
}

/// The path of the source text file in `relative_dir`.
pub fn source_path(relative_dir: &str) -> String {
    format!("{relative_dir}/{SOURCE_NAME}")
}

/// Where a file under `attachments/` lives while its task is in the trash.
pub fn trash_path(relative: &str) -> Option<String> {
    relative
        .starts_with("attachments/")
        .then(|| format!("trash/{relative}"))
}

/// Moves one file inside the store. Does nothing when the source is missing. The emptied
/// source folder is removed.
pub fn move_file(root: &Path, from: &str, to: &str) -> Result<bool, Error> {
    let source = root.join(from);
    if !source.is_file() {
        return Ok(false);
    }
    let target = root.join(to);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(&source, &target)?;
    if let Some(parent) = source.parent() {
        let _ = fs::remove_dir(parent);
    }
    Ok(true)
}

/// The NFC file name of a relative path.
pub fn file_name(relative: &str) -> String {
    slug::nfc(relative.rsplit(['/', '\\']).next().unwrap_or(relative))
}

/// True when the file exists. Names are compared in NFC so that a store copied between
/// file systems with different normalization still resolves.
pub fn exists(root: &Path, relative: &str) -> bool {
    let path = root.join(relative);
    if path.is_file() {
        return true;
    }
    let wanted = file_name(relative);
    let Some(Ok(entries)) = path.parent().map(fs::read_dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        slug::nfc(&entry.file_name().to_string_lossy()) == wanted && entry.path().is_file()
    })
}

/// Fails with the first source that is not an existing file.
pub fn check_sources(sources: &[PathBuf]) -> Result<(), Error> {
    match sources.iter().find(|source| !source.is_file()) {
        Some(missing) => Err(Error::AttachmentNotFound(missing.clone())),
        None => Ok(()),
    }
}

fn numbered(name: &str, number: u32) -> String {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => format!("{stem}-{number}.{extension}"),
        _ => format!("{name}-{number}"),
    }
}

/// Copies `sources` into the task's attachment folder and returns their relative paths.
/// A name that is already taken gets `-2`, `-3`, ... before the extension.
pub fn copy_in(
    root: &Path,
    relative_dir: &str,
    sources: &[PathBuf],
    existing: &[String],
) -> Result<Vec<String>, Error> {
    if sources.is_empty() {
        return Ok(Vec::new());
    }
    let target_dir = root.join(relative_dir);
    fs::create_dir_all(&target_dir)?;

    let mut taken: HashSet<String> = existing.iter().map(|path| file_name(path)).collect();
    taken.insert(SOURCE_NAME.to_string());
    for entry in fs::read_dir(&target_dir)? {
        taken.insert(slug::nfc(&entry?.file_name().to_string_lossy()));
    }

    let mut added = Vec::new();
    for source in sources {
        let original = source
            .file_name()
            .map(|name| slug::nfc(&name.to_string_lossy()))
            .ok_or_else(|| Error::AttachmentNotFound(source.clone()))?;
        let mut name = original.clone();
        let mut number = 2;
        while taken.contains(&name) {
            name = numbered(&original, number);
            number += 1;
        }
        let mut reader = fs::File::open(source)?;
        let mut temporary = tempfile::Builder::new()
            .prefix(".tooktak-")
            .tempfile_in(&target_dir)?;
        io::copy(&mut reader, &mut temporary)?;
        temporary.as_file().sync_all()?;
        temporary
            .persist(target_dir.join(&name))
            .map_err(|error| Error::Io(error.error))?;
        taken.insert(name.clone());
        added.push(format!("{relative_dir}/{name}"));
    }
    Ok(added)
}

/// Writes the source text byte for byte. Returns whether the file changed.
pub fn write_source(root: &Path, relative: &str, text: &str) -> Result<bool, Error> {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    write_if_changed(&path, text.as_bytes())
}

/// Reads the source text. Returns `None` when the file is missing.
pub fn read_source(root: &Path, relative: &str) -> Option<String> {
    fs::read(root.join(relative))
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Deletes one file of a task and its folder when the folder becomes empty.
pub fn remove(root: &Path, relative: &str) -> Result<(), Error> {
    let path = root.join(relative);
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    if let Some(parent) = path.parent() {
        // Fails when the folder still has files, which is what we want.
        let _ = fs::remove_dir(parent);
    }
    Ok(())
}
