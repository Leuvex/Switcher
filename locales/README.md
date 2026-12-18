# Add a language to Switcher

Copy [en-US.toml](en-US.toml) to `Languages` next to `Switcher.exe`. Create the folder if needed. Rename the copy to match its language tag, for example `de-DE.toml`. Save it as UTF-8 and restart Switcher. Open **General → Interface language** and choose the language by its native name. You can switch between loaded languages without restarting.

A small file is enough to try it:

```toml
[language]
code = "de-DE"
name = "Deutsch"

[tabs]
general = "Allgemein"

[general]
language = "&Sprache:"
```

Use a two- or three-letter lowercase language code, optionally followed by a script and a region, as in `zh-Hant-TW`. The filename and `code` must match. `author` is optional. Keep names short (up to 40 characters).

Translate the values and keep the section names and keys. Preserve placeholders such as `{time}`, `{word}`, `{app}`, `{error}` and `{example}` exactly once where they occur. You can move them within a sentence. In button and menu captions, `&` marks a keyboard shortcut. Use `&&` for a literal ampersand. Check that shortcuts on the same page are distinct and labels fit the controls.

Switcher uses English for missing entries. It skips invalid files, including duplicate keys, empty values, control characters, incorrect placeholders and files over 64 KiB. Keep each value within 2048 UTF-8 bytes. Use regular files and keep just one file per language. Switcher checks up to 512 directory entries and reads up to 32 translation files. External files cannot replace the built-in `ru-RU` and `en-US` translations.

To remove a translation, switch to a built-in language, delete the file and restart Switcher. Translations change the interface and examples. Text correction still uses Russian and English.
