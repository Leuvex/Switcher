# Switcher

**English** · [Русский](README.ru.md)

Switcher automatically switches between Russian and English keyboard layouts on Windows. It fixes words typed in the wrong layout and corrects typos as you type. It works offline.

For example, if you type the keys for `hello` with the Russian layout active, Switcher corrects the word and asks Windows to switch to English. At the start of a sentence, the result is `Hello`.

Here are a few corrections in the middle of a sentence:

| Before | After |
|---|---|
| `recieve` | `receive` |
| `examlpe` | `example` |
| `adddress` | `address` |
| `hELLO` | `Hello` |
| `hello ,world` | `hello, world` |

## Features

- Automatic keyboard layout switching and typo correction
- Capitalization, spacing and punctuation fixes
- Custom dictionaries and text replacements
- Per-app exclusions
- Protection for technical terms

## Installation

Switcher supports Windows 10 (x86 and x64) and Windows 11 (x64).

- **Setup** installs Switcher for your Windows account.
- **Portable** runs without installation.

Switcher runs in the background. Click its system tray icon to open settings. Choose **General → Interface language** to switch between English and Russian. You can also [add a translation](locales/README.md) without rebuilding Switcher.

## Privacy

Switcher processes text locally. It does not log your keystrokes or send data over the internet.

## Build from source

Install Rust, the Windows SDK, and Visual Studio Build Tools with C++ support. Run this command in the project directory:

```powershell
cargo build --release --locked
```

The build embeds the dictionaries in the executable.

## Project guides

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Accessibility](ACCESSIBILITY.md)

## License

The source code is available under the [MIT License](LICENSE).

[Dictionaries and third-party components](dictionaries/)
