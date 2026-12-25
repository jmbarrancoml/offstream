//! The files you downloaded: finding, renaming, deleting, and bringing in the ones that you already had.

use crate::srt::{self, Line};
use crate::types::*;
use crate::{Core, files, links};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

const VIDEOS: [&str; 6] = ["mp4", "mkv", "webm", "mov", "m4v", "avi"];
const SOUNDS: [&str; 7] = ["mp3", "m4a", "opus", "flac", "wav", "ogg", "aac"];

impl Core {
    /// The files you downloaded, with a mark on the ones that aren't in their place any more.
    pub fn library(&self) -> Vec<Item> {
        let mut items = self.store.library().unwrap_or_default();
        items.iter_mut().for_each(|item| item.missing = !Path::new(&item.path).exists());
        items
    }

    pub(crate) fn tell_library(&self) {
        self.voice.library(self.library());
    }

    fn item(&self, id: &str) -> Option<Item> {
        self.library().into_iter().find(|item| item.id == id)
    }

    /// Whether a path is one of the files that the app downloaded. The window can't open any other.
    pub fn knows(&self, path: &str) -> bool {
        self.library().iter().any(|item| item.files.iter().any(|file| file == path)) || self.now().jobs.iter().any(|job| job.files.iter().any(|file| file == path))
    }

    /// Looks again at which files are in their place.
    pub fn look_again(&self) {
        self.tell_library();
    }

    /// Moves the files of an item to the Trash and takes it off the list.
    pub fn trash(&self, id: &str) -> Result<(), String> {
        let Some(item) = self.item(id) else { return Ok(()) };
        for file in item.files.iter().map(Path::new).filter(|file| file.exists()) {
            files::trash(file).map_err(|error| error.to_string())?;
        }
        if let Some(cover) = item.thumbnail.map(PathBuf::from).filter(|cover| cover.starts_with(&self.folder)) {
            let _ = fs::remove_file(cover);
        }
        self.store.remove_item(id).map_err(|error| error.to_string())?;
        self.tell_library();
        // Otherwise the finished downloads would still show the deleted file.
        self.remove(id);
        Ok(())
    }

    /// Changes the name of a file and of the ones that go with it.
    pub fn rename(&self, id: &str, name: &str) -> Result<(), String> {
        let Some(mut item) = self.item(id) else { return Ok(()) };
        let main = PathBuf::from(&item.path);
        let (Some(folder), Some(stem)) = (main.parent(), main.file_stem().map(|stem| stem.to_string_lossy().into_owned())) else { return Ok(()) };
        // Files from other clips of the same video have another start, and they keep their name.
        let ending = |file: &String| Path::new(file).file_name().and_then(|name| name.to_string_lossy().strip_prefix(stem.as_str()).map(String::from));
        let endings: Vec<String> = item.files.iter().filter_map(ending).collect();
        let name = files::clean(name);
        if !item.missing && name != stem {
            let free = files::free_name(folder, &name, &endings);
            for file in &mut item.files {
                let Some(ending) = ending(file) else { continue };
                let to = folder.join(format!("{free}{ending}"));
                fs::rename(&*file, &to).map_err(|error| error.to_string())?;
                *file = to.to_string_lossy().into_owned();
            }
            item.path = item.files.first().cloned().unwrap_or(item.path);
        }
        item.title = name;
        self.store.save_item(&item).map_err(|error| error.to_string())?;
        self.tell_library();
        self.change(|now| {
            if let Some(job) = now.jobs.iter_mut().find(|job| job.id == id) {
                (job.files, job.choice.name) = (item.files, Some(item.title));
            }
        });
        Ok(())
    }

    /// Protects an item from its channel's cleanup, or stops protecting it.
    pub fn protect(&self, id: &str, on: bool) {
        if let Some(item) = self.item(id) {
            let _ = self.store.save_item(&Item { protected: on, ..item });
            self.tell_library();
        }
    }

    /// Adds the video and audio files of a folder to the library, and returns how many are new.
    pub fn bring(&self, folder: &Path) -> usize {
        let had: Vec<String> = self.library().into_iter().flat_map(|item| item.files).collect();
        let mut found = vec![];
        gather(folder, 0, &mut found);
        let new: Vec<Item> = found.iter().filter(|path| !had.contains(&path.to_string_lossy().into_owned())).filter_map(|path| known(path)).collect();
        for item in &new {
            let _ = self.store.save_item(item);
            if !item.key.is_empty() {
                let _ = self.store.see(crate::store::ME, [item.key.clone()]);
            }
        }
        self.tell_library();
        new.len()
    }

    /// Asks the sites whether they still have what you downloaded, one every two seconds.
    pub fn check_originals(self: &Arc<Self>) {
        let core = self.clone();
        std::thread::spawn(move || {
            let Ok((tools, settings)) = core.wait_for_tools() else { return };
            for item in core.library().into_iter().filter(|item| links::is_web(&item.url)) {
                if core.now().closing {
                    return;
                }
                let gone = match core.find(&item.url, None, Some(1), &tools, &settings) {
                    Ok(_) => false,
                    Err(trouble) => matches!(trouble.kind, TroubleKind::Gone | TroubleKind::Private),
                };
                if let Some(item) = core.item(&item.id).filter(|item| item.gone != gone) {
                    let _ = core.store.save_item(&Item { gone, ..item });
                    core.tell_library();
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }

    /// The transcript that the window shows next to the player. It comes from the subtitle file beside the video.
    pub fn transcript(&self, id: &str) -> Vec<Line> {
        let Some(item) = self.item(id) else { return vec![] };
        let text = item.files.iter().find(|file| file.ends_with(".srt")).and_then(|file| fs::read_to_string(file).ok());
        text.map(|text| srt::lines(&text)).unwrap_or_default()
    }
}

/// The video and audio files of a folder and its subfolders. Five levels are enough for "channel / year / list".
fn gather(folder: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    for path in fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.')) {
            continue;
        }
        if path.is_dir() && depth < 5 {
            gather(&path, depth + 1, out);
        } else if kind(&path).is_some() {
            out.push(path);
        }
    }
}

fn kind(path: &Path) -> Option<Kind> {
    let ending = path.extension()?.to_string_lossy().to_lowercase();
    if VIDEOS.contains(&ending.as_str()) {
        Some(Kind::Video)
    } else {
        SOUNDS.contains(&ending.as_str()).then_some(Kind::Sound)
    }
}

/// yt-dlp ends its file names with the video's id, like "Title [dQw4w9WgXcQ]". YouTube's ids have eleven characters.
fn youtube_mark(stem: &str) -> Option<(&str, &str)> {
    let (title, mark) = stem.strip_suffix(']')?.rsplit_once('[')?;
    let fits = mark.len() == 11 && mark.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte));
    fits.then(|| (title.trim(), mark))
}

fn known(path: &Path) -> Option<Item> {
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let about = fs::metadata(path).ok()?;
    let mark = youtube_mark(&stem);
    let url = mark.map(|(_, id)| format!("https://www.youtube.com/watch?v={id}")).unwrap_or_default();
    let file = path.to_string_lossy().into_owned();
    // The subtitles and the rest that share its name go with it.
    let beside = fs::read_dir(path.parent()?).ok()?.flatten().map(|entry| entry.path()).filter(|other| other != path && kind(other).is_none() && other.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&format!("{stem}."))));
    let files: Vec<String> = std::iter::once(file.clone()).chain(beside.map(|other| other.to_string_lossy().into_owned())).collect();
    Some(Item {
        id: uuid::Uuid::new_v4().to_string(),
        site: if mark.is_some() { "YouTube".into() } else { String::new() },
        title: mark.map_or(stem.clone(), |(title, _)| title.into()),
        author: None,
        duration: None,
        thumbnail: None,
        kind: kind(path)?,
        quality: path.extension()?.to_string_lossy().to_uppercase(),
        path: file,
        files,
        bytes: about.len(),
        finished: about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs(),
        missing: false,
        key: mark.map(|(_, id)| links::key(&url, id, None)).unwrap_or_default(),
        follow: None,
        published: None,
        protected: false,
        gone: false,
        url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_yt_dlp_says_where_it_came_from() {
        assert_eq!(youtube_mark("Big Buck Bunny [aqz-KE-bpKQ]"), Some(("Big Buck Bunny", "aqz-KE-bpKQ")));
        assert_eq!(youtube_mark("Film [1080p]"), None);
    }

    #[test]
    fn brings_the_files_of_a_folder_with_their_subtitles() {
        let folder = std::env::temp_dir().join(format!("ytdlp-bring-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(folder.join("2026")).unwrap();
        for name in ["2026/Bunny [aqz-KE-bpKQ].mp4", "2026/Bunny [aqz-KE-bpKQ].en.srt", "notes.txt", ".hidden.mp4"] {
            fs::write(folder.join(name), "a").unwrap();
        }
        let mut found = vec![];
        gather(&folder, 0, &mut found);
        assert_eq!(found.len(), 1);
        let item = known(&found[0]).unwrap();
        assert_eq!((item.title.as_str(), item.key.as_str(), item.files.len()), ("Bunny", "youtube:aqz-KE-bpKQ", 2));
        fs::remove_dir_all(folder).unwrap();
    }
}
