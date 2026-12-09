use codeint_model::language::WorkspaceError;
use codeint_model::scan::normalize_relative_path;

use super::xml::{XmlElement, parse_xml};
use super::{ends_with_ascii_ignore_case, parent_dir};

pub(crate) fn validate_sln(path: &str, text: &str) -> Result<(), WorkspaceError> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let base_dir = parent_dir(path);
    let mut saw_header = false;
    let mut in_project = false;
    let mut in_global = false;

    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if starts_with_ascii_ignore_case(line, "Microsoft Visual Studio Solution File") {
            saw_header = true;
            continue;
        }
        if line.starts_with("Project(") {
            if in_project || in_global {
                return Err(sln_error(
                    path,
                    "unexpected Project entry before closing previous section",
                ));
            }
            let rel_path = parse_project_header_path(path, line)?;
            let normalized = rel_path.replace('\\', "/");
            if ends_with_ascii_ignore_case(&normalized, ".csproj") {
                let _ = normalize_relative_path(base_dir, &normalized);
            }
            in_project = true;
            continue;
        }
        if line == "EndProject" {
            if !in_project {
                return Err(sln_error(
                    path,
                    "unexpected EndProject without matching Project",
                ));
            }
            in_project = false;
            continue;
        }
        if line == "Global" {
            if in_project || in_global {
                return Err(sln_error(path, "unexpected Global section"));
            }
            in_global = true;
            continue;
        }
        if line == "EndGlobal" {
            if !in_global {
                return Err(sln_error(
                    path,
                    "unexpected EndGlobal without matching Global",
                ));
            }
            in_global = false;
        }
    }

    if !saw_header {
        return Err(sln_error(
            path,
            "missing Microsoft Visual Studio Solution File header",
        ));
    }
    if in_project {
        return Err(sln_error(path, "unclosed Project block"));
    }
    if in_global {
        return Err(sln_error(path, "unclosed Global section"));
    }
    Ok(())
}

pub(crate) fn validate_slnx(path: &str, text: &str) -> Result<(), WorkspaceError> {
    let root = parse_xml(text).map_err(|reason| WorkspaceError {
        path: path.to_owned(),
        message: format!("malformed .slnx XML: {reason}"),
    })?;
    if !root.local_name().eq_ignore_ascii_case("Solution") {
        return Err(WorkspaceError {
            path: path.to_owned(),
            message: "malformed .slnx XML: expected <Solution> root element".to_owned(),
        });
    }
    let mut stack: Vec<&XmlElement> = vec![&root];
    while let Some(element) = stack.pop() {
        if element.local_name().eq_ignore_ascii_case("Project") {
            let valid_path = element
                .attr("Path")
                .map(str::trim)
                .is_some_and(|value| !value.is_empty());
            if !valid_path {
                return Err(WorkspaceError {
                    path: path.to_owned(),
                    message: "malformed .slnx XML: <Project> element is missing a Path attribute"
                        .to_owned(),
                });
            }
        }
        stack.extend(element.children.iter());
    }
    Ok(())
}

fn parse_project_header_path<'a>(
    manifest_path: &str,
    line: &'a str,
) -> Result<&'a str, WorkspaceError> {
    let Some((lhs, rhs)) = line.split_once('=') else {
        return Err(sln_error(
            manifest_path,
            "malformed Project line: missing '='",
        ));
    };
    let lhs = lhs.trim();
    if !(lhs.starts_with("Project(\"") && lhs.ends_with("\")")) {
        return Err(sln_error(
            manifest_path,
            "malformed Project line: invalid project type GUID header",
        ));
    }
    let fields = parse_quoted_csv(rhs.trim()).ok_or_else(|| {
        sln_error(
            manifest_path,
            "malformed Project line: expected quoted fields",
        )
    })?;
    if fields.len() != 3 {
        return Err(sln_error(
            manifest_path,
            "malformed Project line: expected name, path, and GUID",
        ));
    }
    Ok(fields[1])
}

fn parse_quoted_csv(mut rest: &str) -> Option<Vec<&str>> {
    let mut fields = Vec::new();
    loop {
        let after_open = rest.strip_prefix('"')?;
        let close_idx = after_open.find('"')?;
        fields.push(&after_open[..close_idx]);
        rest = after_open[close_idx + 1..].trim_start();
        if rest.is_empty() {
            return Some(fields);
        }
        rest = rest.strip_prefix(',')?.trim_start();
    }
}

fn sln_error(path: &str, reason: &str) -> WorkspaceError {
    WorkspaceError {
        path: path.to_owned(),
        message: format!("malformed .sln file: {reason}"),
    }
}

fn starts_with_ascii_ignore_case(value: &str, prefix: &str) -> bool {
    value
        .as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}
