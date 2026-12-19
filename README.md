<h1 align="center">Switcher</h1>

<p align="center">
  <strong>Switches keyboard layouts and fixes typos as you type</strong><br>
  Russian and English · Works offline
</p>

<div align="center">

**English** · [Русский](README.ru.md)

</div>

<p align="center">
  <img src="https://img.shields.io/badge/Windows_10_%7C_11-0969da?style=flat-square&amp;logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyNCIgaGVpZ2h0PSIyNCIgdmlld0JveD0iMCAwIDI0IDI0Ij48cGF0aCBmaWxsPSJ3aGl0ZSIgZD0iTTIgMmg5djlIMnptMTEgMGg5djloLTl6TTIgMTNoOXY5SDJ6bTExIDBoOXY5aC05eiIvPjwvc3ZnPg%3D%3D&amp;logoColor=white" alt="Windows 10 / 11">
  <img src="https://img.shields.io/badge/Rust-3d444d?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Local_AI-1a7f37?style=flat-square&amp;logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyNCIgaGVpZ2h0PSIyNCIgdmlld0JveD0iMCAwIDI0IDI0Ij48cGF0aCBmaWxsPSJub25lIiBzdHJva2U9IndoaXRlIiBzdHJva2Utd2lkdGg9IjIiIGQ9Ik01IDVoMTR2MTRINXpNOSA5aDZ2Nkg5ek05IDF2NG02LTR2NE05IDE5djRtNi00djRNMSA5aDRtLTQgNmg0bTE0LTZoNG0tNCA2aDQiLz48L3N2Zz4%3D&amp;logoColor=white" alt="Local AI">
</p>

<p align="center">
  <a href="https://github.com/Leuvex/switcher/releases/latest"><img src="https://img.shields.io/github/v/release/Leuvex/switcher?style=for-the-badge&amp;label=Download&amp;color=1a7f37&amp;labelColor=116329&amp;logo=github&amp;logoColor=white" alt="Download the latest release of Switcher"></a>
  <a href="https://github.com/Leuvex/switcher/wiki/Installation"><img src="https://img.shields.io/badge/Installation-3d444d?style=for-the-badge" alt="Installation guide"></a>
  <a href="https://github.com/Leuvex/switcher/wiki/Hotkeys"><img src="https://img.shields.io/badge/Shortcuts-3d444d?style=for-the-badge" alt="Keyboard shortcuts"></a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="images/en-US/typing-dark.png">
    <source media="(prefers-reduced-motion: reduce)" srcset="images/en-US/typing-light.png">
    <source media="(prefers-color-scheme: dark)" srcset="images/en-US/typing-dark.gif">
    <img src="images/en-US/typing-light.gif" width="912" alt="Switcher changes руддщ to Hello, corrects recieve to receive and picks hotel from the surrounding words.">
  </picture>
</p>

## Corrections as you type

Type `руддщ` and press <kbd>Space</kbd>. Switcher replaces it with `Hello` and switches your keyboard to English so you can keep typing.

**To undo a correction**, press <kbd>Pause</kbd> right after the change. Press the same key **before the space** to switch the last word to the other layout manually. If your keyboard has no <kbd>Pause</kbd> key, [choose a different shortcut](https://github.com/Leuvex/switcher/wiki/Hotkeys).

### How local AI helps

In the demo, `honel` could be a typo for `honey` or `hotel`. After “We stayed at a small…”, Switcher picks **hotel**. The model uses up to six preceding words and runs on your CPU. Your text stays on your computer.

<details>
<summary>More correction examples</summary>

| You type | You get | What changed |
| :--- | :--- | :--- |
| `ghbdtn` | `привет` | Keyboard layout |
| `recieve` | `receive` | Spelling |
| `hELLO` | `Hello` | Capitalization |
| `hello ,world` | `hello, world` | Spacing |

</details>

## Performance and memory use

In our typing test with AI enabled, Switcher averaged **less than 1% CPU** and used about **105 MiB of RAM**. The median delay from releasing the space bar to seeing the correction was **16.4 ms** across 48 corrections.

We tested [Switcher 0.3.1 x64](https://github.com/Leuvex/switcher/releases/tag/v0.3.1) on Windows 10. Results can vary by computer and editor.

| Activity | Average CPU | RAM¹ |
| :--- | ---: | ---: |
| Idle before typing, 60 s | 0.06% | 101 MiB |
| Typing, 57 s | 0.89% | 105 MiB |
| Idle after typing, 65 s | 0.01% | 105 MiB |

¹ We summed memory use across all Switcher processes, counting shared pages proportionally. The table shows the median of those estimates. Task Manager may report a different figure.

<details>
<summary><strong>What AI adds and how we measured it</strong></summary>

In a separate test, the Rust engine ran the same 210,119 checks in each mode. Enabling AI added **0.13 ms** per word on average and increased peak memory use by **25.2 MiB**.

| Engine | AI off | AI on |
| :--- | ---: | ---: |
| Mean time per check | 0.36 ms | 0.50 ms |
| 95th percentile | 1.07 ms | 1.41 ms |
| Peak working set | 93.8 MiB | 119.0 MiB |

These timings cover the engine’s decision only. The peak figures belong to the separate benchmark process and should not be added to the app’s memory use.

The typing test repeated six examples 12 times each in a standard Windows text field using simulated keystrokes. Switcher corrected 48 typos and left 24 correctly typed words unchanged. The engine benchmark ran at the same time. The typing figures include only the installed app and its helper processes.

</details>

## Which download should I choose?

Open the [latest release](https://github.com/Leuvex/switcher/releases/latest) and look under **Assets**. For most PCs, choose the file ending in **`Setup-x64.exe`**.

| Your system | Installer | Portable |
| :--- | :--- | :--- |
| Windows 11 or Windows 10, 64-bit | `Setup-x64.exe` | `Portable-x64.zip` |
| Windows 10, 32-bit | `Setup-x86.exe` | `Portable-x86.zip` |

To run without installing, extract the entire ZIP and open `Switcher.exe`. Click the Switcher icon next to the clock to open settings. To change the language, go to **General → Interface language**.

<details>
<summary><strong>See the settings window</strong></summary>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/en-US/settings-dark.png">
    <img src="images/en-US/settings-light.png" width="760" alt="Switcher settings in English: keyboard layout, spelling corrections, AI and shortcuts">
  </picture>
</p>

[Adjust corrections, sounds and pause duration](https://github.com/Leuvex/switcher/wiki/Settings)

</details>

## Frequently asked questions (FAQ)

<details>
<summary><strong>Does my text leave my computer?</strong></summary>

No. Switcher checks text locally and sends no text, personal rules or usage statistics to a server. You can use it without an internet connection or an account.

[What Switcher can read](https://github.com/Leuvex/switcher/wiki/Privacy)

</details>

<details>
<summary><strong>What does Switcher remember when I undo a correction?</strong></summary>

Switcher keeps no history of the sentences you type. It briefly holds the original word and its replacement in memory so you can undo the change. If you enable **Remember corrections undone by shortcut**, pressing <kbd>Pause</kbd> after an automatic correction can block that specific replacement. Review or remove these rules in [Learning](https://github.com/Leuvex/switcher/wiki/Learning).

</details>

<details>
<summary><strong>Can I turn off AI and keep dictionary checks?</strong></summary>

Yes. Under **General**, clear **Use AI for spelling corrections**. Dictionary checks and keyboard layout switching will still work. To keep AI corrections but ignore surrounding words, clear **Use word context** instead.

</details>

<details>
<summary><strong>Do I need a dedicated GPU?</strong></summary>

No. The model comes with Switcher and runs on your CPU. You don’t need Python or a separate model download.

</details>

<details>
<summary><strong>Does Switcher check passwords?</strong></summary>

Switcher skips fields that Windows identifies as password fields. If a website asks you to enter a sensitive code in a plain text box, choose **Pause for 15 minutes** from the tray menu first.

</details>

<details>
<summary><strong>Can I turn off corrections in just one app?</strong></summary>

Open [Applications](https://github.com/Leuvex/switcher/wiki/Applications) and add the app to your exclusions. If checking is enabled for all apps, turn that option off first. Your saved exclusions will take effect again.

</details>

<details>
<summary><strong>How do I keep a name or project title exactly as I typed it?</strong></summary>

Add the word to your personal dictionary under **Learning**. You can also set up text replacements there, such as expanding `pls` to `please`. For common technical terms, select **Keep IT terms unchanged** under **General**.

</details>

[User guide](https://github.com/Leuvex/switcher/wiki) · [Troubleshooting](https://github.com/Leuvex/switcher/wiki/Troubleshooting) · [Release history](https://github.com/Leuvex/switcher/releases)

<details>
<summary><strong>Build from source and contribute</strong></summary>

Install Rust, the Windows SDK and Visual Studio Build Tools with C++ support. Run this command in the project directory:

```powershell
cargo build --release --locked
```

The build embeds the dictionaries and model in `Switcher.exe`.

[Add a translation](locales/README.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Accessibility](ACCESSIBILITY.md)

</details>

Source code: [MIT](LICENSE). [Dictionary, model and third-party data licenses](dictionaries/NOTICE.txt).
