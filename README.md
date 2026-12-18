# Switcher

**English** · [Русский](README.ru.md)

Switcher automatically switches between Russian and English keyboard layouts on Windows. It fixes words typed in the wrong layout and corrects typos as you type. It works offline.

| Before | After |
|---|---|
| ghbdtn | привет |
| руддщ | hello |
| жызнь | жизнь |
| ка кдела | как дела |
| привет ,как | привет, как |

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

Switcher runs in the background. Open settings from its icon in the system tray.

## Privacy

Switcher processes text locally. It does not log your keystrokes or send data over the internet.

## Build from source

Install Rust, the Windows SDK, and Visual Studio Build Tools with C++ support. Run this command in the project directory:

```powershell
cargo build --release --locked
```

The build embeds the dictionaries in the executable.

## License

The source code is available under the [MIT License](LICENSE).

[Dictionaries and third-party components](dictionaries/)
