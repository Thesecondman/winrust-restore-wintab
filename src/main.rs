#![windows_subsystem = "windows"]

mod config;
mod files;
mod win;

use config::{Change, Config, State};
use files::Paths;
use std::{env, io, process::ExitCode};
use win::tr;

fn main() -> ExitCode {
    let mut args: Vec<_> = env::args().skip(1).collect();
    let quiet = args.last().is_some_and(|a| a == "--quiet");
    if quiet {
        args.pop();
    }
    let action = match args.as_slice() {
        [] => "open",
        [arg] => arg,
        _ => "invalid",
    };
    let silent = quiet || action == "ensure";
    match run(action, quiet) {
        Ok(text) => {
            if quiet && action == "status" {
                println!("{text}");
            } else if !silent && !text.is_empty() {
                win::message(&text, false);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            if silent {
                eprintln!("{action} failed ({error})");
            } else {
                win::message(&error.to_string(), true);
            }
            ExitCode::FAILURE
        }
    }
}

fn run(action: &str, quiet: bool) -> io::Result<String> {
    let paths = Paths::new()?;
    let action = if action == "open" {
        if paths.running_installed()? || quiet {
            "status"
        } else if win::confirm(tr(
            "Install the Win+Tab commands for this Windows account? Desktop settings will stay unchanged until you choose a mode.",
            "要为当前账户安装 Win+Tab 命令吗？在选择模式之前，桌面设置保持不变。",
        )) {
            "install"
        } else {
            return Ok(String::new());
        }
    } else {
        action
    };
    if action == "status" {
        return status(&paths);
    }
    if action == "ensure" && (!paths.state.try_exists()? || paths.deskboxes()?) {
        return Ok(String::new());
    }
    if !matches!(
        action,
        "install" | "uninstall" | "enable" | "enable-native" | "disable" | "restore" | "ensure"
    ) {
        return Err(io::Error::other(
            "restore-win-tab.exe [install | status | enable | enable-native | disable | restore | uninstall] [--quiet]",
        ));
    }
    let _lock = paths.lock()?;
    match action {
        "install" => {
            paths.install()?;
            Ok(tr(
                "Installed. Open Alt+Space and search for Win+Tab to choose a mode. Disable DeskBoxes first if installed.",
                "已安装。按 Alt+Space 搜索 Win+Tab 并选择模式。如已安装 DeskBoxes，请先停用它。",
            ).into())
        }
        "uninstall" => {
            paths.check_uninstall()?;
            let result = change(&paths, Change::Restore)?;
            paths.uninstall()?;
            Ok(format!(
                "{}\n{result}",
                tr(
                    "Removed the Win+Tab commands and helper.",
                    "已移除 Win+Tab 命令和程序。"
                )
            ))
        }
        "enable" => change(&paths, Change::Enable),
        "enable-native" => change(&paths, Change::Native),
        "disable" => change(&paths, Change::Grid),
        "restore" => change(&paths, Change::Restore),
        "ensure" => change(&paths, Change::Ensure),
        _ => unreachable!(),
    }
}

fn change(paths: &Paths, action: Change) -> io::Result<String> {
    let previous = paths.read_state()?;
    if action == Change::Ensure && !State::guard(previous) {
        return Ok(String::new());
    }
    if action == Change::Restore && previous.is_none() {
        return Ok(tr("No saved settings to restore.", "没有待恢复的设置。").into());
    }
    let current = win::read()?;
    let (target, next) = config::plan(action, current, previous, paths.deskboxes()?)?;
    // Keep the first snapshot recoverable even if Windows interrupts a write.
    if next.is_some() && next != previous {
        paths.save_state(next)?;
    }
    if let Err(error) = win::apply(current, target) {
        if next != previous && next.is_some() {
            paths.save_state(previous)?;
        }
        return Err(error);
    }
    if next.is_none() && previous.is_some() {
        paths.save_state(None)?;
    }
    let hint = tr(
        "Save your work, sign out and sign in again to apply the settings.",
        "请保存工作并注销后重新登录，让设置生效。",
    );
    Ok(format!("{}\n\n{hint}", describe(target)))
}

fn describe(config: Config) -> String {
    let value =
        |v: Option<u32>| v.map_or_else(|| tr("unset", "未设置").to_owned(), |n| n.to_string());
    format!(
        "ReplaceExplorer = {}\nNativeDesktop = {}",
        value(config.replace),
        value(config.native)
    )
}

fn status(paths: &Paths) -> io::Result<String> {
    let guard = State::guard(paths.read_state()?);
    let yes_no = |yes| {
        if yes {
            tr("yes", "是")
        } else {
            tr("no", "否")
        }
    };
    let mut text = format!(
        "{}\n\n{}  {}\n{}  {}",
        describe(win::read()?),
        tr(
            "Explorer owns the shell and taskbar",
            "Explorer 托管外壳与任务栏"
        ),
        yes_no(win::explorer_ready()),
        tr("Startup guard enabled", "已启用登录守护"),
        yes_no(guard)
    );
    if paths.deskboxes()? {
        text.push_str(tr(
            "\n\nDeskBoxes detected. Native modes and the guard are paused.",
            "\n\n检测到 DeskBoxes，已暂停原生模式切换和登录守护。",
        ));
    }
    Ok(text)
}
