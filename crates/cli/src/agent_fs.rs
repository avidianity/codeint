use std::fs::{self, OpenOptions};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, thiserror::Error)]
pub(crate) enum AgentError {
    #[error("cannot {action} {}", path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("agent configuration file {} is not valid JSON", path.display())]
    InvalidJson {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("agent configuration file {} is not valid TOML", path.display())]
    InvalidToml {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("cannot serialize JSON configuration for {}", path.display())]
    SerializeJson {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("cannot serialize TOML configuration for {}", path.display())]
    SerializeToml {
        path: PathBuf,
        #[source]
        source: toml::ser::Error,
    },
    #[error(
        "agent configuration file {} must contain a top-level JSON object",
        path.display()
    )]
    ExpectedRootObject { path: PathBuf },
    #[error(
        "agent configuration file {} has a non-object {key} entry",
        path.display()
    )]
    InvalidMcpSection { path: PathBuf, key: &'static str },
    #[error(
        "agent configuration file {} has a non-object {key} server entry",
        path.display()
    )]
    InvalidCodeintEntry { path: PathBuf, key: &'static str },
    #[error("agent configuration file {} is a dangling symlink", path.display())]
    DanglingSymlink { path: PathBuf },
    #[error("{} is not inside a Git repository", path.display())]
    NotAGitRepository { path: PathBuf },
    #[error("invalid Git base ref {base_ref:?}")]
    InvalidBaseRef { base_ref: String },
    #[error("existing {hook} hook at {} is not managed by codeint", path.display())]
    UnmanagedHookExists { hook: &'static str, path: PathBuf },
    #[error("file {} has incomplete or misordered codeint markers", path.display())]
    MalformedMarkers { path: PathBuf },
}

impl AgentError {
    pub(crate) fn io(action: &'static str, path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            action,
            path: path.to_path_buf(),
            source,
        }
    }
}

pub(crate) enum ConfigTarget {
    Missing { write_path: PathBuf },
    Existing { write_path: PathBuf },
}

pub(crate) fn resolve_config_target(path: &Path) -> Result<ConfigTarget, AgentError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ConfigTarget::Missing {
                write_path: path.to_path_buf(),
            });
        }
        Err(source) => {
            return Err(AgentError::io(
                "read agent configuration file",
                path,
                source,
            ));
        }
    };
    if !metadata.file_type().is_symlink() {
        return Ok(ConfigTarget::Existing {
            write_path: path.to_path_buf(),
        });
    }
    resolve_symlink_target(path)
}

fn resolve_symlink_target(path: &Path) -> Result<ConfigTarget, AgentError> {
    match fs::metadata(path) {
        Ok(_) => {
            let write_path = fs::canonicalize(path)
                .map_err(|source| AgentError::io("read agent configuration file", path, source))?;
            Ok(ConfigTarget::Existing { write_path })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(AgentError::DanglingSymlink {
                path: path.to_path_buf(),
            })
        }
        Err(source) => Err(AgentError::io(
            "read agent configuration file",
            path,
            source,
        )),
    }
}

pub(crate) fn read_config_file(path: &Path) -> Result<String, AgentError> {
    fs::read_to_string(path)
        .map_err(|source| AgentError::io("read agent configuration file", path, source))
}

pub(crate) fn atomic_write(target: &Path, bytes: &[u8]) -> Result<(), AgentError> {
    write_atomically(target, bytes, None)
}

pub(crate) fn atomic_write_with_mode(
    target: &Path,
    bytes: &[u8],
    executable: bool,
) -> Result<(), AgentError> {
    let new_mode = if executable { 0o755 } else { 0o644 };
    write_atomically(target, bytes, Some((new_mode, executable)))
}

fn write_atomically(
    target: &Path,
    bytes: &[u8],
    mode_policy: Option<(u32, bool)>,
) -> Result<(), AgentError> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| AgentError::io("create folder", parent, source))?;
    let existing_permissions = existing_file_permissions(target)?;
    let (temp_path, mut file) = create_temp_file(parent, target)?;
    let commit = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        apply_target_permissions(&file, existing_permissions, mode_policy)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, target)
    })();
    if let Err(source) = commit {
        let _ = fs::remove_file(&temp_path);
        return Err(AgentError::io(
            "write agent configuration file",
            target,
            source,
        ));
    }
    Ok(())
}

fn apply_target_permissions(
    file: &fs::File,
    existing_permissions: Option<fs::Permissions>,
    mode_policy: Option<(u32, bool)>,
) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Some(permissions) = existing_permissions {
            let mut mode = permissions.mode();
            if matches!(mode_policy, Some((_, true))) {
                mode |= 0o111;
            }
            return file.set_permissions(fs::Permissions::from_mode(mode));
        }
        if let Some((new_mode, _)) = mode_policy {
            return file.set_permissions(fs::Permissions::from_mode(new_mode));
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = mode_policy;
        if let Some(permissions) = existing_permissions {
            return file.set_permissions(permissions);
        }
        Ok(())
    }
}

fn existing_file_permissions(target: &Path) -> Result<Option<fs::Permissions>, AgentError> {
    match fs::metadata(target) {
        Ok(metadata) => Ok(Some(metadata.permissions())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(AgentError::io(
            "write agent configuration file",
            target,
            source,
        )),
    }
}

fn temp_file_open_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    options
}

fn create_temp_file(parent: &Path, target: &Path) -> Result<(PathBuf, fs::File), AgentError> {
    let base_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config");
    let pid = std::process::id();
    for _ in 0..64 {
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{base_name}.codeint-tmp-{pid}-{seq}"));
        match temp_file_open_options().open(&candidate) {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(source) => {
                return Err(AgentError::io(
                    "write agent configuration file",
                    target,
                    source,
                ));
            }
        }
    }
    Err(AgentError::io(
        "write agent configuration file",
        target,
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "could not allocate a unique temporary file",
        ),
    ))
}
