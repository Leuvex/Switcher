# Contributing to Switcher

Use [Issues](https://github.com/Leuvex/switcher/issues) for bugs and suggestions. If a problem could expose private text or let someone change files without permission, [report it privately](SECURITY.md).

## Report a correction problem

Try to reproduce the problem in a blank document with a made-up example. Search existing issues before [opening a new one](https://github.com/Leuvex/switcher/issues/new).

Include:

- Your Switcher version, Setup or Portable, x86 or x64, and Windows version.
- The app and type of field, the active keyboard layout and any settings relevant to the problem.
- What you typed, where the caret was, which key triggered the change, what you expected and what happened.

For example: “In a blank Notepad document, I typed `recieve` and pressed Space. I expected `Receive`, but the word stayed unchanged.” Mention whether the same thing happens in the middle of a sentence. Capitalization can depend on the word’s position.

Keep private messages, dictionaries, settings files and backups out of issues and pull requests. Crop screenshots to the relevant controls.

## Suggest a change

Describe what you wanted to do and where you got stuck. For a correction rule, include a similar example that should stay unchanged. For a new interface language, follow the [translation guide](locales/README.md).

## Submit a pull request

Fork the repository and create a branch for one change. On Windows, install the [build tools](README.md#build-from-source) and run:

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features portable -- -D warnings
cargo build --release --locked
```

Describe the change, the checks you ran and anything you could not verify. For interface changes, check both English and Russian. For changes to dictionaries or dependencies, include the source and license.

Please follow the [code of conduct](CODE_OF_CONDUCT.md).
