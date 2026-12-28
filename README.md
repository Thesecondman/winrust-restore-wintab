# Restore Windows Native Win+Tab

Use Windows Task View and virtual desktops with the [WinRust](https://github.com/HuhDept/WinRust) taskbar. Choose either the WinRust desktop or the Windows desktop. This per-user command mod uses one Rust executable and the existing `rs-shell --overlay` settings.

## 安装与使用

1. 从 [GitHub Releases](https://github.com/Thesecondman/winrust-restore-wintab/releases/latest) 下载 Windows x64 版 `restore-win-tab.exe`。双击并确认安装，无需管理员权限。商店里的 `.txt` 只提供命令，也可以搜索 `Win+Tab` 选择“下载程序”。
2. 如果已安装 DeskBoxes，先移除它的 WinRust 模组并退出 DeskBoxes。两者会争用 `Win+Tab`。
3. 按 `Alt+Space`，搜索 `Win+Tab`，选择“保留 WinRust 桌面”或“原生桌面”。**保存工作，注销并重新登录**，再按 `Win+Tab` 检查任务视图。
4. “窗口网格”会切回 WinRust 并关闭登录守护。“还原原设置”恢复首次切换前的设置。卸载时，请在下载目录运行 `.\restore-win-tab.exe uninstall`，然后重新登录。

程序界面随 Windows 显示语言切换中英文。安装时不改桌面设置。旧版命令文件会备份为 `restore-win-tab.txt.legacy`，原来的 PowerShell 和 VBS 脚本不会再运行。新版遵循 WinRust 建议，通过重新登录完成切换，省去了需要提权并终止桌面进程的热切换。

如果从 OneDrive 启动时报“拒绝访问”，请检查当前账户能否写入提示中的目标目录。建议将发布版下载到本机的“下载”目录后运行，无需提权。

## Install and use

Requires Windows x64, WinRust with `rs-shell --overlay` and topbar, and the search card for menu commands. Windows must still use Explorer as its normal login shell. This tool leaves Winlogon settings alone.

1. Download [restore-win-tab.exe](https://github.com/Thesecondman/winrust-restore-wintab/releases/latest/download/restore-win-tab.exe), double-click it and confirm. Keep the download for uninstalling. The Mod Store supplies only the command file. Its **get the Rust helper** command opens the release page.
2. If you use DeskBoxes, remove its WinRust mod and quit it first. Its installer selects the WinRust grid and removes this command file. While `deskboxes.txt` or `deskboxes-bar.rhai` is present, this helper blocks native modes, skips the guard and leaves shell values alone on restore.
3. Open **Alt+Space**, search for **Win+Tab** and select a mode. **Save your work, sign out and sign back in.** Press Win+Tab and try creating a virtual desktop. Check **status** to see whether Explorer owns both the shell and the taskbar.

The same actions are available from the downloaded program, for example `.\restore-win-tab.exe enable`. Add `--quiet` to suppress dialogs. Redirect stdout to capture status or stderr to capture errors. Exit code 0 means success, 1 means failure.

If setup reports access denied when launched from OneDrive, check your account's write access to the displayed directory. Use a local Downloads folder for the release. Administrator privileges are unnecessary.

| Action | Effect |
| --- | --- |
| `install` | Copy the executable and commands for this account. Leaves shell settings unchanged. |
| `enable` | Keep WinRust's desktop, set `ReplaceExplorer=0` and clear `NativeDesktop`. |
| `enable-native` | Use Windows desktop icons and menus. Set `ReplaceExplorer=0` and `NativeDesktop=1`. |
| `disable` | Use the WinRust grid, set `ReplaceExplorer=1`, clear `NativeDesktop` and stop the guard. |
| `restore` | Stop the guard and restore the original values where they still match what the mod applied. |
| `status` | Show both registry values, Explorer readiness, guard preference and any DeskBoxes conflict. |
| `ensure` | At launcher startup, restore only `ReplaceExplorer=0` if a native mode was selected. |
| `uninstall` | Run from the downloaded copy. Restore settings, remove the matching command file and remove the installed executable. |

## What changes

- The helper writes two DWORDs under `HKCU\Software\rs-shell` only after you choose a mode. It saves the initial values, including missing entries, in `%LOCALAPPDATA%\WinRust\restore-win-tab\settings.json` beside the installed executable. Restore clears this snapshot. If DeskBoxes is detected, restore discards the snapshot without writing either value.
- `%APPDATA%\WinRust\mods\restore-win-tab.txt` registers the commands and a one-shot startup check. Removing the file in the store stops future checks. Use `uninstall` for full removal. An older VBS command file is backed up with a `.legacy` suffix. Its scripts are left inactive.
- The helper makes no network requests, registers no hotkey, runs no background service and never stops shell processes. The download command opens GitHub in your browser. The executable is unsigned.
- WinRust [yields Win+Tab when Explorer is available](https://github.com/HuhDept/WinRust/blob/07a09c5086fee54049937b1db2ba3169dd50fb66/plugins/topbar/src/run/hook_shortcuts.rs#L254-L261). Its [desktop policy](https://github.com/HuhDept/WinRust/blob/07a09c5086fee54049937b1db2ba3169dd50fb66/docs/native-desktop.md) is read at overlay startup. If an update resets the value after the overlay has started, the guard repairs the next login. Sign out again if needed.

## Build and test on Windows

With stable Rust and a Windows linker, run the following in the repository root.

```powershell
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
cargo build --locked --release
```

The executable at `target\release\restore-win-tab.exe` embeds the command file. The registry test uses a disposable `HKCU\Software\WinRust-WinTab-Test-<pid>` key. File tests use a temporary directory. For a full manual test, use a spare Windows session and verify both desktop modes, grid mode and restoration across sign-ins.

Based on the original Antigravity command mod. The Rust implementation is available under the [MIT License](LICENSE).
