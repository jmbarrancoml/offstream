//! Saves passwords in the Keychain on a Mac, and on other systems in a file. On Linux only your user can read that file.

use std::path::Path;

pub fn save(folder: &Path, name: &str, password: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if crate::system::rehearsal().is_none() {
        return keychain::save(name, password);
    }
    let mut all = file::all(folder);
    all.insert(name.into(), password.into());
    file::write(folder, &all).map_err(|error| error.to_string())
}

pub fn read(folder: &Path, name: &str) -> Option<String> {
    #[cfg(target_os = "macos")]
    if crate::system::rehearsal().is_none() {
        return keychain::read(name);
    }
    file::all(folder).remove(name)
}

pub fn forget(folder: &Path, name: &str) {
    #[cfg(target_os = "macos")]
    if crate::system::rehearsal().is_none() {
        return keychain::forget(name);
    }
    let mut all = file::all(folder);
    if all.remove(name).is_some() {
        let _ = file::write(folder, &all);
    }
}

#[cfg(target_os = "macos")]
mod keychain {
    use security_framework::passwords;

    const SERVICE: &str = "app.offstream.desktop";

    pub fn save(name: &str, password: &str) -> Result<(), String> {
        passwords::set_generic_password(SERVICE, name, password.as_bytes()).map_err(|error| error.to_string())
    }

    pub fn read(name: &str) -> Option<String> {
        String::from_utf8(passwords::get_generic_password(SERVICE, name).ok()?).ok()
    }

    pub fn forget(name: &str) {
        let _ = passwords::delete_generic_password(SERVICE, name);
    }
}

mod file {
    use std::collections::BTreeMap;
    use std::path::Path;

    pub fn all(folder: &Path) -> BTreeMap<String, String> {
        std::fs::read(folder.join("secrets.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn write(folder: &Path, all: &BTreeMap<String, String>) -> std::io::Result<()> {
        use std::io::Write;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(folder.join("secrets.json"))?.write_all(&serde_json::to_vec(all)?)
    }
}
