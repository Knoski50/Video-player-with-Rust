//! Explorer requests carry only absolute local media paths. One message
//! acknowledges the entire selection, so it cannot be forwarded partially.
use crate::files;
use std::path::{Path, PathBuf};

pub const QUEUE: usize = 0x414c4152; // Existing --enqueue protocol.
pub const PLAY: usize = 0x414c4153;
pub const LIMIT: usize = 128 * 1024;

pub struct Open {
    paths: Vec<PathBuf>,
    play: bool,
}

impl Open {
    pub fn encode(args: &[PathBuf]) -> Option<(usize, String)> {
        let (tag, paths) = match args {
            [flag, rest @ ..] if flag == Path::new("--enqueue") => (QUEUE, rest),
            _ => (PLAY, args),
        };
        if paths.is_empty() {
            return None;
        }
        let mut payload = String::new();
        for path in paths {
            if !files::extension_matches(path, files::MEDIA) {
                return None;
            }
            let path = files::local_file(path).ok()?;
            if !payload.is_empty() {
                payload.push('\0');
            }
            payload.push_str(path.to_str()?);
            if payload.len() > LIMIT {
                return None;
            }
        }
        Some((tag, payload))
    }

    pub fn decode(tag: usize, bytes: &[u8]) -> Option<Self> {
        if !matches!(tag, PLAY | QUEUE) || !(1..=LIMIT).contains(&bytes.len()) {
            return None;
        }
        let mut paths = Vec::new();
        for part in std::str::from_utf8(bytes).ok()?.split('\0') {
            let path = Path::new(part);
            if !path.is_absolute() || !files::extension_matches(path, files::MEDIA) {
                return None;
            }
            paths.push(files::local_path(path).ok()?);
        }
        Some(Self {
            paths,
            play: tag == PLAY,
        })
    }

    pub fn append(self, playlist: &mut Vec<PathBuf>) -> Option<PathBuf> {
        let first = self.play.then(|| self.paths[0].clone());
        for path in self.paths {
            if !playlist.contains(&path) {
                playlist.push(path);
            }
        }
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explorer_play_keeps_queue_and_selects_first_even_if_present() {
        let a = std::path::absolute("old.mp4").unwrap();
        let b = std::path::absolute("film ②.mkv").unwrap();
        let c = std::path::absolute("episode.MP4").unwrap();
        let mut list = vec![a.clone(), b.clone()];
        let data = format!("{}\0{}\0{}", b.display(), c.display(), b.display());
        assert_eq!(
            Open::decode(PLAY, data.as_bytes())
                .unwrap()
                .append(&mut list),
            Some(b.clone())
        );
        assert_eq!(list, [a, b, c]);
    }

    #[test]
    fn explorer_queue_does_not_start_playback() {
        let path = std::env::temp_dir().join(format!("Alara {}.mp4", std::process::id()));
        let file = std::fs::File::create_new(&path).unwrap();
        let queue = Open::encode(&["--enqueue".into(), path.clone()]).unwrap();
        let play = Open::encode(std::slice::from_ref(&path)).unwrap();
        drop(file);
        std::fs::remove_file(&path).unwrap();
        let mut list = vec![];
        assert_eq!(
            Open::decode(queue.0, queue.1.as_bytes())
                .unwrap()
                .append(&mut list),
            None
        );
        assert_eq!(list.len(), 1);
        assert_eq!(
            Open::decode(play.0, play.1.as_bytes())
                .unwrap()
                .append(&mut list),
            Some(path)
        );
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn explorer_rejects_commands_and_invalid_batches() {
        assert!(Open::encode(&[]).is_none());
        assert!(Open::encode(&["--torrent-stream".into(), "123".into()]).is_none());
        let path = std::path::absolute("valid.mp4").unwrap();
        let bad = format!("{}\0relative.mp4", path.display());
        assert!(Open::decode(PLAY, bad.as_bytes()).is_none());
        assert!(Open::decode(PLAY, &[255]).is_none());
        assert!(Open::decode(PLAY, &vec![1; LIMIT + 1]).is_none());
        assert!(Open::decode(0, path.to_str().unwrap().as_bytes()).is_none());
    }
}
