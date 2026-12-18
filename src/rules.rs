use crate::norm;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};
#[derive(Default)]
pub struct Rules {
    pub keep: HashSet<String>,
    pub replace: HashMap<String, String>,
    scoped: HashMap<String, Rules>,
    blocked: HashMap<String, HashSet<String>>,
}
fn process(s: &str) -> String {
    let name = s.trim().to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_string()
}
impl Rules {
    pub fn add_it(&mut self) {
        self.add_terms(include_str!("../assets/it.txt"));
    }
    pub fn add_devops(&mut self) {
        self.add_terms(include_str!("../assets/devops.txt"));
    }
    fn add_terms(&mut self, terms: &str) {
        self.keep.extend(
            terms
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.starts_with('#'))
                .map(norm)
                .filter(|s| !self.replace.contains_key(s)),
        );
    }
    pub fn load(dir: &Path, app: &str) -> io::Result<Self> {
        if !dir.is_dir() {
            return Err(io::Error::other("profile directory missing"));
        }
        let mut rules = Self::default();
        for file in ["exceptions.txt", "autocorrect.txt", "blocked.txt"] {
            match fs::read_to_string(dir.join(file)) {
                Ok(data) => rules.parse(file, &data, app)?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
        Ok(rules)
    }
    pub(crate) fn parse(&mut self, file: &str, data: &str, app: &str) -> io::Result<()> {
        let mut local = HashMap::new();
        for (i, row) in data.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = row.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let invalid = || {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{file}: invalid rule at line {}", i + 1),
                )
            };
            let (body, scope) = match line.rsplit_once(" @") {
                Some((_, scope)) if process(scope).is_empty() => return Err(invalid()),
                Some((body, scope)) => (body.trim(), Some(process(scope))),
                None => (line, None),
            };
            let applies = scope
                .as_ref()
                .is_none_or(|name| app.is_empty() || *name == process(app));
            let target = match &scope {
                Some(name) if app.is_empty() => self.scoped.entry(name.clone()).or_default(),
                _ => &mut *self,
            };
            if body.is_empty() {
                return Err(invalid());
            }
            if file == "exceptions.txt" {
                if !applies {
                    continue;
                }
                target.keep.insert(norm(body));
                continue;
            }
            let (from, to) = body.split_once('=').ok_or_else(invalid)?;
            let key = norm(from.trim());
            let value = to.trim();
            if key.is_empty() || value.is_empty() {
                return Err(invalid());
            }
            if !applies {
                continue;
            }
            if file == "blocked.txt" {
                target.blocked.entry(key).or_default().insert(norm(value));
            } else if scope.is_some() && !app.is_empty() {
                local.insert(key, value.to_string());
            } else {
                target.replace.insert(key, value.to_string());
            }
        }
        self.replace.extend(local);
        Ok(())
    }
    pub fn for_app_mut(&mut self, app: &str) -> &mut Self {
        if app.is_empty() {
            self
        } else {
            self.scoped.entry(process(app)).or_default()
        }
    }
    pub(crate) fn scope(&self, app: &str) -> Option<&Self> {
        self.scoped.get(&process(app))
    }
    pub fn block(&mut self, from: &str, to: &str) {
        self.blocked.entry(norm(from)).or_default().insert(norm(to));
    }
    pub fn blocked(&self, key: &str, target: &str) -> bool {
        self.blocked
            .get(key)
            .is_some_and(|set| set.contains(&norm(target)))
    }
    pub fn affects(&self, key: &str) -> bool {
        self.keep.contains(key) || self.replace.contains_key(key) || self.blocked.contains_key(key)
    }
}
