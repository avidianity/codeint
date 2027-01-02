use std::fs;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(windows)]
use crate::harness::{BatchCmdCase, CmdOutcome};

static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(0);

pub(crate) struct TempCaseDir {
    path: PathBuf,
}

impl TempCaseDir {
    pub(crate) fn create(case_id: &str) -> Result<Self, String> {
        let seq = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
        let dir_name = format!("codeint-batch-cmd-{}-{}-{case_id}", std::process::id(), seq);
        let path = std::env::temp_dir().join(dir_name);
        Self::create_at(case_id, path)
    }

    pub(crate) fn create_at(case_id: &str, path: PathBuf) -> Result<Self, String> {
        fs::create_dir(&path)
            .map_err(|err| format!("case `{case_id}` cannot create {}: {err}", path.display()))?;
        Ok(Self { path })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn write_script(&self, case_id: &str, script: &str) -> Result<PathBuf, String> {
        let script_path = self.path.join("case.bat");
        fs::write(&script_path, script.as_bytes())
            .map_err(|err| format!("case `{case_id}` cannot write case.bat: {err}"))?;
        Ok(script_path)
    }
}

impl Drop for TempCaseDir {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.path) {
            let message = format!("cannot remove {}: {err}", self.path.display());
            if std::thread::panicking() {
                eprintln!("{message}");
            } else {
                panic!("{message}");
            }
        }
    }
}

#[cfg(windows)]
pub(crate) fn run_case(case: &BatchCmdCase) -> Result<CmdOutcome, String> {
    let dir = TempCaseDir::create(case.id)?;
    let _script_path = dir.write_script(case.id, &case.script)?;
    let output = Command::new("cmd.exe")
        .args(["/D", "/E:ON", "/C", "case.bat"])
        .current_dir(dir.path())
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("case `{}` cannot run cmd.exe: {err}", case.id))?;
    Ok(CmdOutcome {
        exit_code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}
