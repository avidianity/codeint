use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::command::{RetryPolicy, run_checked, run_download_with_retry, stdout_text};
use crate::error::{EvaluationError, io_error};
use crate::recall::OracleFile;

const PYTHON_ORACLE: &str = include_str!("../oracles/python/oracle.py");
const GO_ORACLE: &str = include_str!("../oracles/go/oracle.go");
const PHP_ORACLE: &str = include_str!("../oracles/php/oracle.php");
const DART_PUBSPEC: &str = include_str!("../oracles/dart/pubspec.yaml");
const DART_ORACLE: &str = include_str!("../oracles/dart/bin/oracle.dart");
const CSHARP_CSPROJ: &str = include_str!("../oracles/csharp/Oracle.csproj");
const CSHARP_ORACLE: &str = include_str!("../oracles/csharp/Program.cs");
const POWERSHELL_ORACLE: &str = include_str!("../oracles/powershell/oracle.ps1");

struct Runtime {
    language: &'static str,
    program: &'static str,
    version_args: &'static [&'static str],
    minimum: (u32, u32),
}

const RUNTIMES: [Runtime; 6] = [
    Runtime {
        language: "python",
        program: "python3",
        version_args: &["--version"],
        minimum: (3, 12),
    },
    Runtime {
        language: "go",
        program: "go",
        version_args: &["version"],
        minimum: (1, 24),
    },
    Runtime {
        language: "php",
        program: "php",
        version_args: &["-r", "echo PHP_VERSION;"],
        minimum: (8, 1),
    },
    Runtime {
        language: "dart",
        program: "dart",
        version_args: &["--version"],
        minimum: (3, 11),
    },
    Runtime {
        language: "csharp",
        program: "dotnet",
        version_args: &["--version"],
        minimum: (8, 0),
    },
    Runtime {
        language: "powershell",
        program: "pwsh",
        version_args: &["-Version"],
        minimum: (7, 4),
    },
];

pub(crate) struct OracleCommand {
    program: PathBuf,
    args: Vec<OsString>,
    fallback_args: Option<Vec<OsString>>,
}

pub(crate) enum PreparedOracle {
    Ready(OracleCommand),
    Unavailable(String),
}

pub(crate) fn prepare_oracles<'language>(
    languages: impl IntoIterator<Item = &'language str>,
    workspace: &Path,
    overrides: &BTreeMap<String, PathBuf>,
    retry_policy: RetryPolicy,
) -> BTreeMap<String, PreparedOracle> {
    languages
        .into_iter()
        .filter_map(|language| {
            let prepared = match overrides.get(language) {
                Some(program) => PreparedOracle::Ready(OracleCommand {
                    program: program.clone(),
                    args: Vec::new(),
                    fallback_args: None,
                }),
                None => prepare_runtime(
                    RUNTIMES
                        .iter()
                        .find(|runtime| runtime.language == language)?,
                    workspace,
                    retry_policy,
                ),
            };
            Some((language.to_owned(), prepared))
        })
        .collect()
}

fn prepare_runtime(
    runtime: &Runtime,
    workspace: &Path,
    retry_policy: RetryPolicy,
) -> PreparedOracle {
    if let Err(reason) = check_version(runtime) {
        return PreparedOracle::Unavailable(reason);
    }
    let folder = workspace.join(runtime.language);
    match build_oracle(runtime.language, &folder, retry_policy) {
        Ok(command) => PreparedOracle::Ready(command),
        Err(error) => PreparedOracle::Unavailable(error.to_string()),
    }
}

pub(crate) fn parse_version(text: &str) -> Option<(u32, u32)> {
    let start = text.find(|character: char| character.is_ascii_digit())?;
    let mut parts = text[start..]
        .split(|character: char| !character.is_ascii_digit())
        .map(str::parse::<u32>);
    Some((parts.next()?.ok()?, parts.next()?.ok()?))
}

fn check_version(runtime: &Runtime) -> Result<(), String> {
    let text =
        stdout_text(Command::new(runtime.program).args(runtime.version_args)).map_err(|error| {
            format!(
                "{} {}.{}+ is not available: {error}",
                runtime.program, runtime.minimum.0, runtime.minimum.1
            )
        })?;
    let version = parse_version(&text)
        .ok_or_else(|| format!("cannot read the {} version from {text:?}", runtime.program))?;
    if version < runtime.minimum {
        return Err(format!(
            "{} {}.{} is older than the required {}.{}",
            runtime.program, version.0, version.1, runtime.minimum.0, runtime.minimum.1
        ));
    }
    Ok(())
}

fn write_source(path: &Path, text: &str) -> Result<(), EvaluationError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io_error(parent))?;
    }
    std::fs::write(path, text).map_err(io_error(path))
}

fn interpreted(program: &str, script: PathBuf) -> OracleCommand {
    OracleCommand {
        program: PathBuf::from(program),
        args: vec![script.into_os_string()],
        fallback_args: None,
    }
}

fn php_args(short_open_tag: &str, script: &Path) -> Vec<OsString> {
    vec![
        OsString::from("-d"),
        OsString::from(format!("short_open_tag={short_open_tag}")),
        script.as_os_str().to_os_string(),
    ]
}

fn build_oracle(
    language: &str,
    folder: &Path,
    retry_policy: RetryPolicy,
) -> Result<OracleCommand, EvaluationError> {
    match language {
        "python" => {
            write_source(&folder.join("oracle.py"), PYTHON_ORACLE)?;
            Ok(interpreted("python3", folder.join("oracle.py")))
        }
        "php" => {
            let script = folder.join("oracle.php");
            write_source(&script, PHP_ORACLE)?;
            Ok(OracleCommand {
                program: PathBuf::from("php"),
                args: php_args("1", &script),
                fallback_args: Some(php_args("0", &script)),
            })
        }
        "powershell" => {
            let script = folder.join("oracle.ps1");
            write_source(&script, POWERSHELL_ORACLE)?;
            Ok(OracleCommand {
                program: PathBuf::from("pwsh"),
                args: vec![
                    OsString::from("-NoProfile"),
                    OsString::from("-NonInteractive"),
                    OsString::from("-File"),
                    script.into_os_string(),
                ],
                fallback_args: None,
            })
        }
        "go" => build_go_oracle(folder),
        "dart" => build_dart_oracle(folder, retry_policy),
        _ => build_csharp_oracle(folder, retry_policy),
    }
}

fn compiled(program: PathBuf) -> OracleCommand {
    OracleCommand {
        program,
        args: Vec::new(),
        fallback_args: None,
    }
}

fn build_go_oracle(folder: &Path) -> Result<OracleCommand, EvaluationError> {
    let source = folder.join("oracle.go");
    write_source(&source, GO_ORACLE)?;
    let binary = folder.join("oracle");
    run_checked(
        Command::new("go")
            .arg("build")
            .arg("-o")
            .arg(&binary)
            .arg(&source)
            .current_dir(folder),
    )?;
    Ok(compiled(binary))
}

fn build_dart_oracle(
    folder: &Path,
    retry_policy: RetryPolicy,
) -> Result<OracleCommand, EvaluationError> {
    write_source(&folder.join("pubspec.yaml"), DART_PUBSPEC)?;
    write_source(&folder.join("bin/oracle.dart"), DART_ORACLE)?;
    run_download_with_retry("Dart oracle packages (dart pub get)", retry_policy, || {
        let mut command = Command::new("dart");
        command
            .args(["pub", "get"])
            .env("PUB_CACHE", folder.join(".pub-cache"))
            .current_dir(folder);
        command
    })?;
    let binary = folder.join("oracle");
    run_checked(
        Command::new("dart")
            .args(["compile", "exe", "bin/oracle.dart", "-o"])
            .arg(&binary)
            .env("PUB_CACHE", folder.join(".pub-cache"))
            .current_dir(folder),
    )?;
    Ok(compiled(binary))
}

fn dotnet_oracle_command(folder: &Path) -> Command {
    let mut command = Command::new("dotnet");
    command
        .env("NUGET_PACKAGES", folder.join(".nuget-packages"))
        .env("DOTNET_CLI_HOME", folder.join(".dotnet-home"))
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1")
        .env("DOTNET_NOLOGO", "1")
        .current_dir(folder);
    command
}

fn build_csharp_oracle(
    folder: &Path,
    retry_policy: RetryPolicy,
) -> Result<OracleCommand, EvaluationError> {
    write_source(&folder.join("Oracle.csproj"), CSHARP_CSPROJ)?;
    write_source(&folder.join("Program.cs"), CSHARP_ORACLE)?;
    run_download_with_retry("C# oracle packages (dotnet restore)", retry_policy, || {
        let mut command = dotnet_oracle_command(folder);
        command.args(["restore", "Oracle.csproj"]);
        command
    })?;
    let out_dir = folder.join("out");
    run_checked(
        dotnet_oracle_command(folder)
            .args([
                "build",
                "Oracle.csproj",
                "-c",
                "Release",
                "--no-restore",
                "--nologo",
                "-o",
            ])
            .arg(&out_dir),
    )?;
    Ok(interpreted("dotnet", out_dir.join("Oracle.dll")))
}

fn invoke_oracle(
    program: &Path,
    args: &[OsString],
    checkout: &Path,
    listing: &Path,
    paths: &[&str],
) -> Result<Vec<OracleFile>, EvaluationError> {
    let mut text = String::new();
    for path in paths {
        text.push_str(path);
        text.push('\0');
    }
    std::fs::write(listing, text).map_err(io_error(listing))?;
    let output = run_checked(
        Command::new(program)
            .args(args)
            .arg(listing)
            .current_dir(checkout),
    )?;
    let records: Vec<OracleFile> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str(line).map_err(|error| EvaluationError::Command {
                command: program.display().to_string(),
                detail: format!("printed a line that is not an oracle record: {error}"),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    validate_oracle_paths(program, paths, &records)?;
    Ok(records)
}

fn validate_oracle_paths(
    program: &Path,
    expected: &[&str],
    records: &[OracleFile],
) -> Result<(), EvaluationError> {
    let mut counts: BTreeMap<&str, isize> = BTreeMap::new();
    for path in expected {
        *counts.entry(*path).or_default() += 1;
    }
    for record in records {
        *counts.entry(record.path.as_str()).or_default() -= 1;
    }
    let missing = counts.values().filter(|count| **count > 0).count();
    let unexpected = counts.values().filter(|count| **count < 0).count();
    if missing == 0 && unexpected == 0 {
        return Ok(());
    }
    Err(EvaluationError::Command {
        command: program.display().to_string(),
        detail: format!(
            "oracle output did not match requested files (expected {}, got {}, missing paths: {missing}, unexpected paths: {unexpected})",
            expected.len(),
            records.len(),
        ),
    })
}

fn contains_xml_prolog(checkout: &Path, relative_path: &str) -> bool {
    std::fs::read(checkout.join(relative_path)).is_ok_and(|bytes| {
        bytes
            .windows(5)
            .any(|window| window.eq_ignore_ascii_case(b"<?xml"))
    })
}

fn replace_recovered(records: &mut [OracleFile], retried: Vec<OracleFile>) {
    let recovered: BTreeMap<String, OracleFile> = retried
        .into_iter()
        .filter(|record| !record.is_unparsable())
        .map(|record| (record.path.clone(), record))
        .collect();
    for record in records {
        if record.is_unparsable()
            && let Some(replacement) = recovered.get(&record.path).cloned()
        {
            *record = replacement;
        }
    }
}

pub(crate) fn run_oracle(
    oracle: &OracleCommand,
    checkout: &Path,
    scratch: &Path,
    paths: &[&str],
) -> Result<Vec<OracleFile>, EvaluationError> {
    let mut records = invoke_oracle(
        &oracle.program,
        &oracle.args,
        checkout,
        &scratch.join("oracle-files.txt"),
        paths,
    )?;
    let Some(fallback_args) = &oracle.fallback_args else {
        return Ok(records);
    };
    let mut seen = BTreeSet::new();
    let retry_paths: Vec<&str> = records
        .iter()
        .filter(|record| record.is_unparsable())
        .map(|record| record.path.as_str())
        .filter(|path| seen.insert(*path) && contains_xml_prolog(checkout, path))
        .collect();
    if retry_paths.is_empty() {
        return Ok(records);
    }
    let retried = invoke_oracle(
        &oracle.program,
        fallback_args,
        checkout,
        &scratch.join("oracle-files-fallback.txt"),
        &retry_paths,
    )?;
    replace_recovered(&mut records, retried);
    Ok(records)
}

#[cfg(test)]
mod tests;
