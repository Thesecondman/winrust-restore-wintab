use crate::win::tr;
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub replace: Option<u32>,
    pub native: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    original: Config,
    applied: Config,
}

impl State {
    pub fn guard(saved: Option<Self>) -> bool {
        saved.is_some_and(|s| s.applied.replace == Some(0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Enable,
    Native,
    Grid,
    Restore,
    Ensure,
}

pub fn plan(
    action: Change,
    current: Config,
    saved: Option<State>,
    deskboxes: bool,
) -> io::Result<(Config, Option<State>)> {
    if deskboxes && matches!(action, Change::Enable | Change::Native) {
        return Err(io::Error::other(tr(
            "DeskBoxes controls Win+Tab. Remove its WinRust mod and quit DeskBoxes before enabling Windows Task View.",
            "DeskBoxes 正在接管 Win+Tab。请先移除其 WinRust 模组并退出 DeskBoxes，再启用原生任务视图。",
        )));
    }
    if action == Change::Ensure {
        let mut target = current;
        if !deskboxes && State::guard(saved) {
            target.replace = Some(0);
        }
        return Ok((target, saved));
    }
    if action == Change::Restore {
        let mut target = current;
        // Respect a later change made outside this mod, including a DeskBoxes install.
        if let Some(s) = saved.filter(|_| !deskboxes) {
            if current.replace == s.applied.replace {
                target.replace = s.original.replace;
            }
            if current.native == s.applied.native {
                target.native = s.original.native;
            }
        }
        return Ok((target, None));
    }
    let applied = Config {
        replace: Some(u32::from(action == Change::Grid)),
        native: (action == Change::Native).then_some(1),
    };
    let original = saved.map_or(current, |s| s.original);
    Ok((applied, Some(State { original, applied })))
}

#[cfg(test)]
mod tests {
    use super::{Change::*, *};

    const GRID: Config = Config {
        replace: Some(1),
        native: None,
    };
    const CUSTOM: Config = Config {
        replace: Some(0),
        native: None,
    };
    const NATIVE: Config = Config {
        replace: Some(0),
        native: Some(1),
    };

    #[test]
    fn startup_is_opt_in_and_does_not_undo_grid() {
        assert_eq!(plan(Ensure, GRID, None, false).unwrap(), (GRID, None));
        let (current, saved) = plan(Enable, GRID, None, false).unwrap();
        assert_eq!(current, CUSTOM);
        let reset = Config {
            replace: Some(1),
            native: Some(1),
        };
        assert_eq!(plan(Ensure, reset, saved, false).unwrap(), (NATIVE, saved));
        let (current, saved) = plan(Grid, current, saved, false).unwrap();
        assert_eq!(current, GRID);
        assert_eq!(plan(Ensure, current, saved, false).unwrap(), (GRID, saved));
    }

    #[test]
    fn first_snapshot_survives_switches_and_missing_values() {
        let original = Config {
            replace: None,
            native: Some(0),
        };
        let (current, saved) = plan(Native, original, None, false).unwrap();
        assert_eq!(current, NATIVE);
        let (current, saved) = plan(Enable, current, saved, false).unwrap();
        assert_eq!(current, CUSTOM);
        assert_eq!(
            plan(Restore, current, saved, false).unwrap(),
            (original, None)
        );
    }

    #[test]
    fn restores_only_settings_still_owned_by_the_mod() {
        let (_, saved) = plan(Native, GRID, None, false).unwrap();
        let external = Config {
            replace: Some(0),
            native: Some(0),
        };
        let expected = Config {
            replace: Some(1),
            native: Some(0),
        };
        assert_eq!(
            plan(Restore, external, saved, false).unwrap(),
            (expected, None)
        );
    }

    #[test]
    fn avoids_fighting_deskboxes() {
        let (_, saved) = plan(Enable, NATIVE, None, false).unwrap();
        assert!(plan(Native, GRID, None, true).is_err());
        assert!(plan(Enable, GRID, None, true).is_err());
        assert_eq!(plan(Ensure, GRID, saved, true).unwrap(), (GRID, saved));
        assert_eq!(plan(Restore, GRID, saved, true).unwrap(), (GRID, None));
    }
}
