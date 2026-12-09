use codeint_model::language::WorkspaceError;
use codeint_model::scan::normalize_relative_path;

use super::xml::{XmlElement, parse_xml_root};
use super::{ends_with_ascii_ignore_case, parent_dir, starts_with_ascii_ignore_case};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlnSection {
    TopLevel,
    Project,
    Global,
}

struct SlnValidator<'a> {
    path: &'a str,
    base_dir: &'a str,
    saw_header: bool,
    section: SlnSection,
}

impl<'a> SlnValidator<'a> {
    fn new(path: &'a str) -> Self {
        Self {
            path,
            base_dir: parent_dir(path),
            saw_header: false,
            section: SlnSection::TopLevel,
        }
    }

    fn step(&mut self, line: &str) -> Result<(), WorkspaceError> {
        if starts_with_ascii_ignore_case(line, "Microsoft Visual Studio Solution File") {
            self.saw_header = true;
            return Ok(());
        }
        if line.starts_with("Project(") {
            return self.enter_project(line);
        }
        match line {
            "EndProject" => self.transition(
                SlnSection::Project,
                SlnSection::TopLevel,
                "unexpected EndProject without matching Project",
            ),
            "Global" => self.transition(
                SlnSection::TopLevel,
                SlnSection::Global,
                "unexpected Global section",
            ),
            "EndGlobal" => self.transition(
                SlnSection::Global,
                SlnSection::TopLevel,
                "unexpected EndGlobal without matching Global",
            ),
            _ => Ok(()),
        }
    }

    fn enter_project(&mut self, line: &str) -> Result<(), WorkspaceError> {
        if self.section != SlnSection::TopLevel {
            return Err(sln_error(
                self.path,
                "unexpected Project entry before closing previous section",
            ));
        }
        let rel_path = parse_project_header_path(self.path, line)?;
        let normalized = rel_path.replace('\\', "/");
        if ends_with_ascii_ignore_case(&normalized, ".csproj") {
            let _ = normalize_relative_path(self.base_dir, &normalized);
        }
        self.section = SlnSection::Project;
        Ok(())
    }

    fn transition(
        &mut self,
        expected: SlnSection,
        next: SlnSection,
        reason: &str,
    ) -> Result<(), WorkspaceError> {
        if self.section != expected {
            return Err(sln_error(self.path, reason));
        }
        self.section = next;
        Ok(())
    }

    fn finish(self) -> Result<(), WorkspaceError> {
        if !self.saw_header {
            return Err(sln_error(
                self.path,
                "missing Microsoft Visual Studio Solution File header",
            ));
        }
        match self.section {
            SlnSection::TopLevel => Ok(()),
            SlnSection::Project => Err(sln_error(self.path, "unclosed Project block")),
            SlnSection::Global => Err(sln_error(self.path, "unclosed Global section")),
        }
    }
}

pub(crate) fn validate_sln(path: &str, text: &str) -> Result<(), WorkspaceError> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut validator = SlnValidator::new(path);
    for line in body.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        validator.step(line)?;
    }
    validator.finish()
}

pub(crate) fn validate_slnx(path: &str, text: &str) -> Result<(), WorkspaceError> {
    let root = parse_xml_root(path, text, ".slnx", "Solution")?;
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
