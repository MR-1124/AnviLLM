//! Where `anvillm-model.json` lies.

use std::path::PathBuf;

const NAME: &str = "anvillm-model.json";

/// Beside the program, which on Windows is in the user's own folder.
#[cfg(any(windows, test))]
pub fn place() -> Result<PathBuf, String> {
    beside()
}

/// With the chats, because a program that was installed can't write beside itself, and an update replaces its folder.
/// One that is beside the program already stays in use.
#[cfg(not(any(windows, test)))]
pub fn place() -> Result<PathBuf, String> {
    if let Some(file) = beside().ok().filter(|file| file.is_file()) {
        return Ok(file);
    }
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty()).ok_or("this user has no home folder")?;
    Ok(PathBuf::from(home).join(".local/share/AnviLLM").join(NAME))
}

fn beside() -> Result<PathBuf, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    Ok(program.with_file_name(NAME))
}
