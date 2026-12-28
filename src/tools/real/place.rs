//! Finds the real place of a path on the disk, and refuses everything outside the folder.
//!
//! [`super::super::path`] has already looked at the words. Here links are followed, because a
//! link inside the folder can point anywhere.

use std::path::{Component, Path, PathBuf};

pub struct Place {
    /// Without any links in it.
    pub path: PathBuf,
    /// The folder, also without links.
    pub root: PathBuf,
    /// The same, seen from the folder and with `/`, for the model and the user.
    pub name: String,
    pub exists: bool,
}

/// The place of `path`. What does not exist yet gets the place it would have.
pub fn find(folder: &Path, path: &str) -> Result<Place, String> {
    let root = folder.canonicalize().map_err(|error| {
        format!("The project folder can't be opened ({error}). Ask the user to choose it again.")
    })?;
    let mut place = root.clone();
    let mut exists = true;
    for part in path.split(['/', '\\']).filter(|part| !part.is_empty() && *part != ".") {
        // The words were checked before, but this is the last door.
        if !matches!(Path::new(part).components().next(), Some(Component::Normal(name)) if name == part) {
            return Err(outside(path));
        }
        place.push(part);
        // A link that leads nowhere counts as something, so nothing is written through it.
        exists = exists && place.symlink_metadata().is_ok();
        if exists {
            place = place.canonicalize().map_err(|error| format!("{path}: {error}"))?;
            if !place.starts_with(&root) {
                return Err(outside(path));
            }
        }
    }
    let name = match place.strip_prefix(&root) {
        Ok(rest) if rest.as_os_str().is_empty() => ".".to_owned(),
        Ok(rest) => rest.to_string_lossy().replace('\\', "/"),
        Err(_) => return Err(outside(path)),
    };
    Ok(Place { path: place, root, name, exists })
}

/// For changes. Links are not followed at all, so the user sees the true name before allowing
/// a change.
pub fn find_to_change(folder: &Path, path: &str) -> Result<Place, String> {
    let place = find(folder, path)?;
    let asked: Vec<_> =
        path.split(['/', '\\']).filter(|part| !part.is_empty() && *part != ".").collect();
    let same = match cfg!(windows) {
        true => asked.join("/").to_lowercase() == place.name.to_lowercase(),
        false => asked.join("/") == place.name,
    };
    match same {
        true => Ok(place),
        false => Err(format!("{path} is a link to {}. Use that path instead.", place.name)),
    }
}

pub fn existing(folder: &Path, path: &str) -> Result<Place, String> {
    let place = find(folder, path)?;
    match place.exists {
        true => Ok(place),
        false => Err(format!("There is no {path}. Use list_dir to see what is there.")),
    }
}

fn outside(path: &str) -> String {
    format!("{path} leads out of the project folder, so it can't be used.")
}

/// Without the `\\?\` that Windows puts in front, which many compilers don't understand.
pub fn plain(path: &Path) -> PathBuf {
    match path.to_str().and_then(|path| path.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.into(),
        _ => path.to_owned(),
    }
}
