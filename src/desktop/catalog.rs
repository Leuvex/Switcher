use std::collections::BTreeMap;

pub struct Catalog {
    pub code: String,
    pub name: String,
    pub strings: BTreeMap<String, String>,
}

fn tag(code: &str) -> bool {
    let mut parts = code.split('-').peekable();
    let lang = parts.next().unwrap_or_default();
    if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    if parts
        .peek()
        .is_some_and(|p| p.len() == 4 && p.bytes().all(|b| b.is_ascii_alphabetic()))
    {
        parts.next();
    }
    if let Some(region) = parts.next()
        && !(region.len() == 2 && region.bytes().all(|b| b.is_ascii_alphabetic())
            || region.len() == 3 && region.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    parts.next().is_none()
}

fn fields(text: &str) -> Option<Vec<&str>> {
    let mut tokens = Vec::new();
    for part in text.split_inclusive('}') {
        if let Some((_, name)) = part.split_once('{') {
            let name = name.strip_suffix('}')?;
            if !matches!(name, "time" | "app" | "example" | "word" | "error") {
                return None;
            }
            tokens.push(name);
        } else if part.ends_with('}') {
            return None;
        }
    }
    tokens.sort_unstable();
    Some(tokens)
}

impl Catalog {
    pub fn parse(text: &str, code: &str) -> Result<Self, String> {
        let mut sections: BTreeMap<String, BTreeMap<String, String>> =
            toml::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let mut language = sections.remove("language").ok_or("missing [language]")?;
        let name = language.remove("name").ok_or("missing language.name")?;
        if !tag(code)
            || language.remove("code").as_deref() != Some(code)
            || name.trim().is_empty()
            || name.chars().count() > 40
            || name.chars().any(char::is_control)
            || language.keys().any(|k| k != "author")
        {
            return Err(format!("invalid language metadata: {code}"));
        }
        let mut strings = BTreeMap::new();
        for (section, entries) in sections {
            for (key, value) in entries {
                let id = format!("{section}.{key}");
                if section.contains('.')
                    || key.contains('.')
                    || value.trim().is_empty()
                    || value.len() > 2048
                    || value.chars().any(char::is_control)
                    || fields(&value).is_none()
                {
                    return Err(format!("invalid translation: {id}"));
                }
                strings.insert(id, value);
            }
        }
        if strings.is_empty() {
            return Err("empty translation".into());
        }
        Ok(Self {
            code: code.to_owned(),
            name,
            strings,
        })
    }

    pub fn check(&self, base: &Self, complete: bool) -> Result<(), String> {
        if !self
            .strings
            .keys()
            .any(|key| base.strings.contains_key(key))
        {
            return Err("no recognized translations".into());
        }
        for (key, value) in &self.strings {
            match base.strings.get(key) {
                Some(original) if fields(value) != fields(original) => {
                    return Err(format!("placeholder mismatch: {key}"));
                }
                None if complete => return Err(format!("unknown key: {key}")),
                _ => (),
            }
        }
        if complete && let Some(key) = base.strings.keys().find(|k| !self.strings.contains_key(*k))
        {
            return Err(format!("missing key: {key}"));
        }
        Ok(())
    }
}

pub fn bundled() -> Result<[Catalog; 2], String> {
    let ru = Catalog::parse(include_str!("../../locales/ru-RU.toml"), "ru-RU")?;
    let en = Catalog::parse(include_str!("../../locales/en-US.toml"), "en-US")?;
    en.check(&ru, true)?;
    Ok([ru, en])
}
