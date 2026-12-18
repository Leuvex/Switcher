use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    time::{Duration, Instant},
};
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "[bool; 7]", into = "[bool; 7]")]
pub(super) struct Options {
    pub layout: bool,
    pub spelling: bool,
    pub spaces: bool,
    pub case: bool,
    pub sentences: bool,
    pub deep: bool,
    pub it: bool,
}
impl From<[bool; 7]> for Options {
    fn from([layout, spelling, spaces, case, sentences, deep, it]: [bool; 7]) -> Self {
        Self {
            layout,
            spelling,
            spaces,
            case,
            sentences,
            deep,
            it,
        }
    }
}
impl Options {
    pub fn controls(self) -> [bool; 7] {
        let Self {
            layout,
            spelling,
            spaces,
            case,
            sentences,
            deep,
            it,
        } = self;
        [layout, spelling, spaces, case, sentences, deep, it]
    }
}
impl From<Options> for [bool; 7] {
    fn from(value: Options) -> Self {
        value.controls()
    }
}

#[derive(PartialEq, Eq, Copy, Clone)]
enum Snapshot {
    Missing,
    Invalid,
    Valid(Options),
}
fn read(path: &Path) -> Snapshot {
    let mut file = match fs::File::open(path) {
        Ok(file) => file.take(4097),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Snapshot::Missing,
        Err(_) => return Snapshot::Invalid,
    };
    let mut bytes = Vec::new();
    if file.read_to_end(&mut bytes).is_err() || bytes.len() > 4096 {
        return Snapshot::Invalid;
    }
    serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
        .map_or(Snapshot::Invalid, Snapshot::Valid)
}
pub(super) struct Watch {
    current: Snapshot,
    pending: Option<(Snapshot, Instant)>,
    pub warning: bool,
}
impl Watch {
    pub fn open(path: &Path, defaults: Options) -> (Self, Options) {
        let current = read(path);
        let options = if let Snapshot::Valid(values) = current {
            values
        } else {
            defaults
        };
        (
            Self {
                current,
                pending: None,
                warning: current == Snapshot::Invalid,
            },
            options,
        )
    }
    pub fn refresh(&mut self, path: &Path, now: Instant) -> Option<Result<Options, ()>> {
        let next = read(path);
        if next == self.current {
            self.pending = None;
            return None;
        }
        match self.pending {
            Some((last, since)) if last == next => {
                if now.saturating_duration_since(since) < Duration::from_millis(400) {
                    return None;
                }
            }
            _ => {
                self.pending = Some((next, now));
                return None;
            }
        }
        self.pending = None;
        self.current = next;
        self.warning = !matches!(next, Snapshot::Valid(_));
        Some(if let Snapshot::Valid(values) = next {
            Ok(values)
        } else {
            Err(())
        })
    }
    pub fn save(&mut self, path: &Path, values: Options) -> io::Result<()> {
        if self.current == Snapshot::Invalid || read(path) != self.current {
            return Err(io::Error::other("settings changed externally"));
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec(&values)?)?;
            file.sync_all()?;
            drop(file);
            if read(path) != self.current {
                return Err(io::Error::other("settings changed during save"));
            }
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result?;
        self.current = Snapshot::Valid(values);
        self.warning = false;
        self.pending = None;
        Ok(())
    }
}
