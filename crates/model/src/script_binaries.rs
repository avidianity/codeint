use std::collections::HashSet;

use crate::RepoPath;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScriptBinaryInvocation {
    pub package_root: Option<String>,
    pub binary: String,
    pub source: RepoPath,
    pub script_name: Option<String>,
}

const PACKAGE_BIN_ALIASES: &[(&str, &[&str])] = &[
    ("typescript", &["tsc", "tsserver"]),
    ("@changesets/cli", &["changeset"]),
    ("@playwright/test", &["playwright"]),
    ("@sveltejs/kit", &["svelte-kit"]),
    ("@sveltejs/package", &["svelte-package"]),
    ("@babel/cli", &["babel"]),
    ("@tailwindcss/cli", &["tailwindcss"]),
    ("@commitlint/cli", &["commitlint"]),
    ("@arethetypeswrong/cli", &["attw"]),
    ("@angular/cli", &["ng"]),
    ("@nestjs/cli", &["nest"]),
    ("@docusaurus/core", &["docusaurus"]),
    ("@remix-run/dev", &["remix"]),
    ("@storybook/cli", &["storybook"]),
    ("@astrojs/check", &["astro-check"]),
    ("npm-run-all", &["run-s", "run-p"]),
    ("npm-run-all2", &["npm-run-all", "run-s", "run-p"]),
    ("webpack-cli", &["webpack"]),
    ("postcss-cli", &["postcss"]),
    ("cpy-cli", &["cpy"]),
    ("del-cli", &["del"]),
    ("markdownlint-cli", &["markdownlint"]),
    ("less", &["lessc"]),
    ("start-server-and-test", &["start-test"]),
    ("nuxt", &["nuxi"]),
];

const GENERIC_SCOPED_TAILS: &[&str] = &[
    "all",
    "bash",
    "build",
    "bun",
    "cat",
    "check",
    "clean",
    "cli",
    "config",
    "core",
    "coverage",
    "cp",
    "dev",
    "dist",
    "docs",
    "echo",
    "env",
    "fix",
    "format",
    "git",
    "lint",
    "loader",
    "mkdir",
    "mv",
    "node",
    "npm",
    "npx",
    "package",
    "plugin",
    "pnpm",
    "preset",
    "publish",
    "release",
    "rm",
    "run",
    "serve",
    "sh",
    "src",
    "start",
    "test",
    "tests",
    "typecheck",
    "types",
    "utils",
    "watch",
    "yarn",
];

const DIST_TAGS: &[&str] = &["latest", "next", "beta", "alpha", "canary", "rc"];

const BUILTIN_AND_OS_BINARIES: &[&str] = &[
    "!",
    ".",
    ":",
    "[",
    "[[",
    "]",
    "]]",
    "alias",
    "apk",
    "apt",
    "apt-get",
    "ar",
    "artisan",
    "asdf",
    "ash",
    "at",
    "awk",
    "aws",
    "az",
    "basename",
    "bash",
    "bazel",
    "bg",
    "break",
    "brew",
    "buck2",
    "builtin",
    "bun",
    "bundle",
    "bundler",
    "bunx",
    "bzip2",
    "cargo",
    "case",
    "cat",
    "cc",
    "cd",
    "chgrp",
    "chmod",
    "choco",
    "chown",
    "cksum",
    "clang",
    "clang++",
    "clear",
    "cmake",
    "cmd",
    "cmp",
    "comm",
    "command",
    "compgen",
    "complete",
    "composer",
    "continue",
    "coproc",
    "corepack",
    "cp",
    "crontab",
    "csh",
    "curl",
    "cut",
    "dart",
    "dash",
    "date",
    "dd",
    "declare",
    "deno",
    "df",
    "diff",
    "dig",
    "dirname",
    "dirs",
    "disown",
    "dnf",
    "do",
    "docker",
    "docker-compose",
    "done",
    "dotnet",
    "dpkg",
    "du",
    "echo",
    "egrep",
    "elif",
    "elixir",
    "else",
    "enable",
    "env",
    "erl",
    "esac",
    "eval",
    "exec",
    "exit",
    "export",
    "expr",
    "false",
    "fc",
    "fg",
    "fgrep",
    "fi",
    "file",
    "find",
    "fish",
    "flutter",
    "fnm",
    "fold",
    "for",
    "function",
    "g++",
    "gcc",
    "gcloud",
    "gem",
    "getopts",
    "gh",
    "git",
    "go",
    "gpg",
    "gradle",
    "gradlew",
    "grep",
    "gunzip",
    "gzip",
    "hash",
    "head",
    "helm",
    "help",
    "history",
    "hostname",
    "id",
    "if",
    "ifconfig",
    "in",
    "install",
    "ip",
    "jar",
    "java",
    "javac",
    "jobs",
    "join",
    "jq",
    "just",
    "kill",
    "kotlinc",
    "ksh",
    "kubectl",
    "ld",
    "less",
    "let",
    "ln",
    "local",
    "logout",
    "ls",
    "lsof",
    "make",
    "man",
    "mapfile",
    "md5",
    "md5sum",
    "mise",
    "mix",
    "mkdir",
    "mktemp",
    "more",
    "mv",
    "mvn",
    "nano",
    "nc",
    "netstat",
    "nice",
    "ninja",
    "nix",
    "nl",
    "nm",
    "node",
    "nohup",
    "npm",
    "nproc",
    "npx",
    "nslookup",
    "nvm",
    "od",
    "open",
    "openssl",
    "pacman",
    "paste",
    "patch",
    "pgrep",
    "php",
    "ping",
    "pip",
    "pip3",
    "pipx",
    "pkg-config",
    "pkill",
    "pnpm",
    "pnpx",
    "pod",
    "podman",
    "poetry",
    "popd",
    "powershell",
    "printenv",
    "printf",
    "ps",
    "pushd",
    "pwd",
    "pwsh",
    "pyenv",
    "python",
    "python3",
    "rake",
    "read",
    "readarray",
    "readlink",
    "readonly",
    "realpath",
    "rebar3",
    "return",
    "rev",
    "rm",
    "rmdir",
    "rsync",
    "ruby",
    "rustc",
    "rustup",
    "scp",
    "screen",
    "sed",
    "select",
    "seq",
    "service",
    "set",
    "setopt",
    "sh",
    "sha1sum",
    "sha256sum",
    "shasum",
    "shift",
    "shopt",
    "sleep",
    "sort",
    "source",
    "split",
    "ssh",
    "ssh-add",
    "ssh-agent",
    "ssh-keygen",
    "stat",
    "strip",
    "stty",
    "sudo",
    "suspend",
    "swift",
    "sysctl",
    "systemctl",
    "tail",
    "tar",
    "task",
    "tcsh",
    "tee",
    "terraform",
    "test",
    "then",
    "time",
    "timeout",
    "times",
    "tmux",
    "touch",
    "tr",
    "trap",
    "tree",
    "true",
    "tty",
    "type",
    "typeset",
    "ulimit",
    "umask",
    "unalias",
    "uname",
    "uniq",
    "unset",
    "until",
    "unzip",
    "uptime",
    "uv",
    "venv",
    "vi",
    "vim",
    "virtualenv",
    "volta",
    "wait",
    "wc",
    "wget",
    "which",
    "while",
    "whoami",
    "winget",
    "xargs",
    "xcodebuild",
    "xcrun",
    "xz",
    "yarn",
    "yes",
    "yq",
    "yum",
    "zcat",
    "zig",
    "zip",
    "zsh",
    "{",
    "}",
];

pub fn is_builtin_or_os_binary(binary: &str) -> bool {
    BUILTIN_AND_OS_BINARIES.binary_search(&binary).is_ok()
}

pub fn package_provides_binary(package_name: &str, binary: &str) -> bool {
    if package_name == binary {
        return true;
    }
    if let Some((_, aliases)) = PACKAGE_BIN_ALIASES
        .iter()
        .find(|&&(pkg, _)| pkg == package_name)
        && aliases.contains(&binary)
    {
        return true;
    }
    scoped_binary_tail(package_name).is_some_and(|tail| tail == binary)
}

pub fn package_matches_script_tokens(package_name: &str, script_tokens: &HashSet<String>) -> bool {
    if script_tokens.contains(package_name) {
        return true;
    }
    if let Some((_, aliases)) = PACKAGE_BIN_ALIASES
        .iter()
        .find(|&&(pkg, _)| pkg == package_name)
        && aliases.iter().any(|alias| script_tokens.contains(*alias))
    {
        return true;
    }
    scoped_binary_tail(package_name).is_some_and(|tail| script_tokens.contains(tail))
}

fn scoped_binary_tail(package_name: &str) -> Option<&str> {
    let (_, tail) = package_name.strip_prefix('@')?.split_once('/')?;
    (tail.len() >= 3 && !GENERIC_SCOPED_TAILS.contains(&tail)).then_some(tail)
}

pub fn normalize_script_command_token(token: &str) -> &str {
    let bin = strip_node_modules_bin_prefix(token);
    strip_valid_package_version(bin)
}

pub fn is_checkable_binary_name(binary: &str) -> bool {
    let Some(first) = binary.bytes().next() else {
        return false;
    };
    if matches!(first, b'-' | b'.' | b'/') {
        return false;
    }
    if binary
        .bytes()
        .any(|byte| matches!(byte, b'$' | b'`' | b'=' | b'\\'))
    {
        return false;
    }
    if first != b'@' && binary.contains('/') {
        return false;
    }
    !is_builtin_or_os_binary(binary)
}

fn strip_node_modules_bin_prefix(token: &str) -> &str {
    if let Some(rest) = token.strip_prefix("node_modules/.bin/") {
        return rest;
    }
    if let Some((_, rest)) = token.rsplit_once("/node_modules/.bin/") {
        return rest;
    }
    token
}

fn strip_valid_package_version(bin: &str) -> &str {
    if let Some(rest) = bin.strip_prefix('@') {
        let Some((scope, after_scope)) = rest.split_once('/') else {
            return bin;
        };
        let Some((name, version)) = after_scope.split_once('@') else {
            return bin;
        };
        if is_valid_pkg_segment(scope)
            && is_valid_pkg_segment(name)
            && is_valid_version_or_tag(version)
        {
            return &bin[..bin.len() - version.len() - 1];
        }
        return bin;
    }
    let Some((name, version)) = bin.split_once('@') else {
        return bin;
    };
    if is_valid_pkg_segment(name) && is_valid_version_or_tag(version) {
        return name;
    }
    bin
}

fn is_valid_pkg_segment(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with('.')
        && !segment.starts_with('-')
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn is_valid_version_or_tag(version: &str) -> bool {
    let Some(first) = version.bytes().next() else {
        return false;
    };
    if version.contains('/') || version.contains('@') {
        return false;
    }
    if DIST_TAGS.contains(&version) {
        return true;
    }
    first.is_ascii_digit() || matches!(first, b'^' | b'~' | b'*' | b'=' | b'<' | b'>')
}

#[cfg(test)]
mod tests {
    use super::{
        BUILTIN_AND_OS_BINARIES, is_builtin_or_os_binary, is_checkable_binary_name,
        package_provides_binary,
    };

    #[test]
    fn builtin_and_os_binaries_are_sorted_for_binary_search() {
        for pair in BUILTIN_AND_OS_BINARIES.windows(2) {
            assert!(
                pair[0] < pair[1],
                "BUILTIN_AND_OS_BINARIES must be strictly sorted: {:?} >= {:?}",
                pair[0],
                pair[1]
            );
        }
    }

    #[test]
    fn skips_builtins_and_paths_and_checks_npm_binaries() {
        assert!(is_builtin_or_os_binary("echo"));
        assert!(is_builtin_or_os_binary("cargo"));
        assert!(is_builtin_or_os_binary("npx"));
        assert!(!is_checkable_binary_name("./scripts/build.sh"));
        assert!(!is_checkable_binary_name("/usr/bin/env"));
        assert!(!is_checkable_binary_name("$TOOL"));
        assert!(is_checkable_binary_name("eslint"));
        assert!(is_checkable_binary_name("@biomejs/biome"));
        assert!(package_provides_binary("typescript", "tsc"));
        assert!(package_provides_binary("@biomejs/biome", "biome"));
        assert!(!package_provides_binary("typescript", "eslint"));
    }
}
