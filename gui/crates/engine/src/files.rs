//! Browsing and reading signal files, only inside the allowed folders.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use domain::analysis::Separator;
use domain::signal;
use domain::views::{Listing, Place, Preview};

use crate::{EngineError, Result};

/// Files shown per folder; signal folders can hold tens of thousands.
const MAX_LISTED: usize = 300;
/// Signal files are a few MB; anything much larger is a mistake.
const MAX_FILE: u64 = 256 * 1024 * 1024;
/// Points per curve sent to the page.
pub(crate) const MAX_POINTS: usize = 1200;

/// The folders the user may read from.
#[derive(Clone, Debug)]
pub(crate) struct Places(Vec<(String, PathBuf)>);

/// How to read a signal for the preview.
#[derive(Clone, Debug)]
pub struct PreviewOptions {
    pub extension: String,
    pub separator: Separator,
    pub skip_lines: usize,
    pub column: usize,
    /// Which of the matching files, in name order.
    pub index: usize,
}

impl Places {
    /// Folders that don't exist are left out.
    pub fn new(places: &[(&str, &Path)]) -> Self {
        Self(
            places
                .iter()
                .filter_map(|(label, path)| Some(((*label).to_owned(), path.canonicalize().ok()?)))
                .collect(),
        )
    }

    /// The real path behind `path`, if it lies in one of the places. Links and
    /// `..` are resolved first, so neither leads outside.
    pub fn resolve(&self, path: &str) -> Result<PathBuf> {
        let real = Path::new(path.trim())
            .canonicalize()
            .map_err(|_| EngineError::NotFound)?;
        if self.0.iter().any(|(_, root)| real.starts_with(root)) {
            Ok(real)
        } else {
            Err(EngineError::Refused(format!(
                "Only folders under {} can be used.",
                self.0
                    .iter()
                    .map(|(_, p)| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(" and ")
            )))
        }
    }

    /// The folder's contents. Without a path, or with one that is gone, the
    /// first place; for a file, the folder it is in.
    pub fn browse(&self, path: Option<&str>) -> Result<Listing> {
        let start = path
            .filter(|p| !p.trim().is_empty())
            .and_then(|p| self.resolve(p).ok());
        let mut dir = match start {
            Some(dir) => dir,
            None => self
                .0
                .first()
                .map(|(_, p)| p.clone())
                .ok_or(EngineError::NotFound)?,
        };
        if dir.is_file() {
            dir.pop();
        }
        let mut folders = Vec::new();
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            // A name that isn't UTF-8 can't be written to the .cfg file.
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            match std::fs::metadata(entry.path()) {
                Ok(meta) if meta.is_dir() => folders.push(name),
                Ok(meta) if meta.is_file() => files.push(name),
                _ => {}
            }
        }
        folders.sort_unstable();
        files.sort_unstable();
        let at_top = self.0.iter().any(|(_, root)| *root == dir);
        Ok(Listing {
            parent: (!at_top).then(|| dir.parent().map(text)).flatten(),
            path: text(&dir),
            common_extension: common_extension(&files),
            file_count: files.len(),
            files: files.into_iter().take(MAX_LISTED).collect(),
            folders,
            places: self
                .0
                .iter()
                .map(|(label, p)| Place {
                    label: label.clone(),
                    path: text(p),
                })
                .collect(),
        })
    }

    /// Reads one signal: the file itself, or the `index`-th match in a folder.
    pub fn preview(&self, path: &str, options: &PreviewOptions) -> Result<Preview> {
        let path = self.resolve(path)?;
        let (file, index, count) = if path.is_dir() {
            let names = matching(&path, &options.extension)?;
            let Some(last) = names.len().checked_sub(1) else {
                return Err(EngineError::Refused(format!(
                    "No files in this folder end with “{}”.",
                    options.extension.trim()
                )));
            };
            let index = options.index.min(last);
            (path.join(&names[index]), index, names.len())
        } else {
            (path, 0, 1)
        };
        let contents = read(&file)?;
        let (info, points) = signal::read(
            &contents,
            options.separator,
            options.skip_lines,
            options.column,
        );
        Ok(Preview {
            file: file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            index,
            count,
            info,
            points: signal::thin(&points, MAX_POINTS),
        })
    }
}

pub(crate) fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The names in `dir` that end with `extension`, sorted.
pub(crate) fn matching(dir: &Path, extension: &str) -> Result<Vec<String>> {
    let extension = extension.trim();
    let mut names: Vec<String> = std::fs::read_dir(dir)?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok()?;
            (name.ends_with(extension) && std::fs::metadata(entry.path()).ok()?.is_file())
                .then_some(name)
        })
        .collect();
    names.sort_unstable();
    Ok(names)
}

/// A text file's contents; bytes that aren't UTF-8 are replaced.
pub(crate) fn read(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() > MAX_FILE {
        return Err(EngineError::Refused(
            "This file is too large to be a signal.".to_owned(),
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn common_extension(names: &[String]) -> Option<String> {
    let mut counts = BTreeMap::<&str, usize>::new();
    for name in names {
        if let Some((_, extension)) = name.rsplit_once('.') {
            *counts.entry(extension).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, n)| *n)
        .map(|(e, _)| format!(".{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Places) {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        std::fs::create_dir_all(data.join("in")).unwrap();
        std::fs::write(tmp.path().join("secret.txt"), "0 1\n").unwrap();
        for (name, text) in [
            ("b.txt", "0 1\n1 3\n"),
            ("a.txt", "0 5\n1 6\n"),
            ("c.dat", "0 0\n"),
        ] {
            std::fs::write(data.join("in").join(name), text).unwrap();
        }
        std::os::unix::fs::symlink(tmp.path(), data.join("out")).unwrap();
        let places = Places::new(&[("Data", &data), ("Gone", Path::new("/no/such"))]);
        (tmp, places)
    }

    fn options(index: usize) -> PreviewOptions {
        PreviewOptions {
            extension: ".txt".into(),
            separator: Separator::Whitespace,
            skip_lines: 0,
            column: 1,
            index,
        }
    }

    #[test]
    fn nothing_outside_the_places() {
        let (tmp, places) = setup();
        let data = tmp.path().join("data");
        for bad in [
            text(tmp.path()),
            format!("{}/../secret.txt", data.display()),
            format!("{}/out/secret.txt", data.display()),
            "/etc/passwd".to_owned(),
        ] {
            assert!(
                matches!(places.resolve(&bad), Err(EngineError::Refused(_))),
                "{bad}"
            );
        }
        assert!(places.resolve(&text(&data.join("in/a.txt"))).is_ok());
    }

    #[test]
    fn browses_folders() {
        let (tmp, places) = setup();
        let top = places.browse(None).unwrap();
        assert_eq!(top.parent, None);
        assert!(top.folders.contains(&"in".to_owned()));
        assert_eq!(top.places.len(), 1);
        let inside = places
            .browse(Some(&text(&tmp.path().join("data/in/a.txt"))))
            .unwrap();
        assert_eq!(inside.files, ["a.txt", "b.txt", "c.dat"]);
        assert_eq!(inside.common_extension.as_deref(), Some(".txt"));
        assert_eq!(inside.parent.as_deref(), Some(top.path.as_str()));
    }

    #[test]
    fn previews_the_nth_match() {
        let (tmp, places) = setup();
        let dir = text(&tmp.path().join("data/in"));
        let p = places.preview(&dir, &options(1)).unwrap();
        assert_eq!((p.file.as_str(), p.index, p.count), ("b.txt", 1, 2));
        assert_eq!(p.points, [(0.0, 1.0), (1.0, 3.0)]);
        assert_eq!(places.preview(&dir, &options(99)).unwrap().index, 1);
        let none = PreviewOptions {
            extension: ".csv".into(),
            ..options(0)
        };
        assert!(matches!(
            places.preview(&dir, &none),
            Err(EngineError::Refused(_))
        ));
    }
}
