use crate::{config::State, win::tr};
use std::{
    env, fs,
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const MOD: &[u8] = include_bytes!("../restore-win-tab.txt");
const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x04000000;

pub struct Paths {
    helper: PathBuf,
    commands: PathBuf,
    pub state: PathBuf,
}

impl Paths {
    pub fn new() -> io::Result<Self> {
        fn folder(key: &str) -> io::Result<PathBuf> {
            env::var_os(key)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .ok_or_else(|| io::Error::other(format!("Missing {key}")))
        }
        Ok(Self::at(&folder("LOCALAPPDATA")?, &folder("APPDATA")?))
    }

    pub fn at(local: &Path, roaming: &Path) -> Self {
        let dir = local.join(r"WinRust\restore-win-tab");
        Self {
            helper: dir.join("restore-win-tab.exe"),
            commands: roaming.join(r"WinRust\mods\restore-win-tab.txt"),
            state: dir.join("settings.json"),
        }
    }

    pub fn deskboxes(&self) -> io::Result<bool> {
        Ok(self.commands.with_file_name("deskboxes.txt").try_exists()?
            || self
                .commands
                .with_file_name("deskboxes-bar.rhai")
                .try_exists()?)
    }

    pub fn running_installed(&self) -> io::Result<bool> {
        Ok(self.helper.try_exists()?
            && self.helper.canonicalize()? == env::current_exe()?.canonicalize()?)
    }

    pub fn lock(&self) -> io::Result<fs::File> {
        let folder = self.helper.parent().unwrap();
        fs::create_dir_all(folder).map_err(|error| {
            io::Error::new(error.kind(), format!("{} ({error})", folder.display()))
        })?;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
            .open(self.helper.with_file_name("change.lock"))
            .map_err(|error| io::Error::new(error.kind(), format!("change.lock ({error})")))
    }

    pub fn read_state(&self) -> io::Result<Option<State>> {
        match fs::read(&self.state) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn save_state(&self, state: Option<State>) -> io::Result<()> {
        match state {
            Some(s) => atomic_write(&self.state, &serde_json::to_vec_pretty(&s)?),
            None => remove(&self.state),
        }
    }

    pub fn install(&self) -> io::Result<()> {
        if self.commands.try_exists()? && fs::read(&self.commands)? != MOD {
            let text = fs::read_to_string(&self.commands)?;
            if !text.contains(r"\WinRust\mods\data\restore-win-tab.vbs") {
                return Err(io::Error::other(tr(
                    "A different restore-win-tab.txt exists. Back it up and move it before installing.",
                    "已有不同版本的 restore-win-tab.txt。请先备份并移走该文件。",
                )));
            }
            let backup = self.commands.with_extension("txt.legacy");
            if !backup.try_exists()? {
                atomic_write(&backup, text.as_bytes())?;
            } else if fs::read(&backup)? != text.as_bytes() {
                return Err(io::Error::other(
                    "Different restore-win-tab.txt.legacy already exists",
                ));
            }
        }
        fs::create_dir_all(self.commands.parent().unwrap())?;
        if !self.running_installed()? {
            atomic_write(&self.helper, &fs::read(env::current_exe()?)?)?;
        }
        if !self.commands.try_exists()? || fs::read(&self.commands)? != MOD {
            atomic_write(&self.commands, MOD)?;
        }
        Ok(())
    }

    pub fn check_uninstall(&self) -> io::Result<()> {
        if self.running_installed()? {
            return Err(io::Error::other(tr(
                "Run uninstall from the downloaded copy outside the installation directory.",
                "请用安装目录外下载的程序执行 uninstall。",
            )));
        }
        Ok(())
    }

    pub fn uninstall(&self) -> io::Result<()> {
        if self.commands.try_exists()? && fs::read(&self.commands)? == MOD {
            remove(&self.commands)?;
        }
        remove(&self.helper)
    }
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installation_respects_local_edits_and_migrates_legacy_launcher() -> io::Result<()> {
        let dir = env::temp_dir().join(format!("wintab-files-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let paths = Paths::at(&dir.join("Local 目录"), &dir.join("Roaming 目录"));
        let lock = paths.lock()?;
        assert!(paths.lock().is_err());
        fs::create_dir_all(paths.commands.parent().unwrap())?;
        fs::write(&paths.commands, "unrelated")?;
        assert!(paths.install().is_err());
        assert!(!paths.helper.try_exists()?);
        let old =
            r#"startup old = wscript.exe "%APPDATA%\WinRust\mods\data\restore-win-tab.vbs" ensure"#;
        fs::write(&paths.commands, old)?;
        paths.install()?;
        paths.install()?;
        assert_eq!(fs::read(&paths.commands)?, MOD);
        assert_eq!(
            fs::read_to_string(paths.commands.with_extension("txt.legacy"))?,
            old
        );
        assert!(!paths.state.try_exists()?);
        fs::write(paths.commands.with_file_name("deskboxes.txt"), "")?;
        assert!(paths.deskboxes()?);
        fs::write(&paths.commands, "edited")?;
        paths.uninstall()?;
        assert!(!paths.helper.try_exists()?);
        assert_eq!(fs::read_to_string(&paths.commands)?, "edited");
        drop(lock);
        fs::remove_dir_all(dir)
    }
}
