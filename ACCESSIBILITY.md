# Accessibility in Switcher

Switcher uses standard Windows dialogs, tabs, buttons and lists. The interface is available in English and Russian.

## Keyboard controls

- Open the Switcher shortcut again while the app is running to bring up settings.
- Use `Tab` and `Shift+Tab` to move between controls. With focus on the tabs, use the arrow keys to change pages. Press `Space` to toggle a checkbox.
- On **General**, the **Interface language** list follows **Profiles…** in the tab order. Use the arrow keys to choose a language. The change takes effect immediately.
- The default `Pause` shortcut undoes a recent correction or converts a word to the other keyboard layout. If your keyboard has no `Pause` key, choose a different shortcut on **General**, such as `Ctrl+F8`. Choose **Disabled** to release the shortcut.

The status line at the bottom of settings shows whether correction is active and when a timed pause ends. You can check it without relying on the tray icon’s color.

## What has been checked

The keyboard focus order between **Profiles…** and **Interface language** has been checked in both languages. Switching languages in a test dialog preserved the selected rule and unsaved text.

## Screen readers and display scaling

End-to-end navigation with Narrator, NVDA and JAWS has not been verified. In particular, the announcement of status changes, the columns in the **Learning** list and the volume slider still need testing.

Caption measurements cover 100%, 125%, 150% and 200% scaling. Actual windows have been inspected at one scale. High contrast and moving a window between displays with different scaling still need testing.

## Report a barrier

[Open an issue](https://github.com/Leuvex/switcher/issues/new) with the Windows version, Switcher version, interface language, display scale and assistive technology you use. Name the control, the keys you pressed and what you expected to hear or see. Use made-up text and leave out personal information.
