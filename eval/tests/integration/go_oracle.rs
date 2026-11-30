use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};
use tempfile::TempDir;

const LINE_DIRECTIVES: &str = concat!(
    "package sample\n",
    "\n",
    "import \"fmt\"\n",
    "\n",
    "//line virtual.xgo:100\n",
    "func classify(v int) int {\n",
    "\tif v > 0 && v < 10 {\n",
    "\t\treturn 1\n",
    "\t}\n",
    "\tfmt.Println(v)\n",
    "\treturn 0\n",
    "}\n",
    "\n",
    "func second(v int) int {\n",
    "//line other.y:500\n",
    "\tfor i := 0; i < v; i++ {\n",
    "\t\tif i == 1 || i == 2 {\n",
    "\t\t\treturn i\n",
    "\t\t}\n",
    "\t}\n",
    "\treturn 0\n",
    "}\n",
);

fn go_is_new_enough() -> bool {
    let Ok(output) = Command::new("go").args(["env", "GOVERSION"]).output() else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let Some(rest) = text.trim().strip_prefix("go") else {
        return false;
    };
    let mut pieces = rest.split('.');
    let major = pieces.next().and_then(|value| value.parse::<u32>().ok());
    let minor = pieces.next().and_then(|value| value.parse::<u32>().ok());
    matches!((major, minor), (Some(maj), Some(min)) if (maj, min) >= (1, 24))
}

fn require_go() -> bool {
    if go_is_new_enough() {
        return true;
    }
    eprintln!("SKIPPED: go 1.24 or newer is not available, so the Go oracle is untested");
    false
}

fn run_go_oracle_on(checkout: &Path, paths: &[&str]) -> Vec<Value> {
    let build_dir = TempDir::new().expect("build folder");
    let binary = build_dir.path().join("oracle");
    let oracle_source = Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/go/oracle.go");
    let build = Command::new("go")
        .arg("build")
        .arg("-o")
        .arg(&binary)
        .arg(&oracle_source)
        .output()
        .expect("build the Go oracle");
    assert!(build.status.success(), "{build:?}");

    let mut listing = String::new();
    for path in paths {
        listing.push_str(path);
        listing.push('\0');
    }
    std::fs::write(checkout.join("list.bin"), listing).expect("write list");

    let output = Command::new(&binary)
        .arg("list.bin")
        .current_dir(checkout)
        .output()
        .expect("run the Go oracle");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).expect("one JSON record per line"))
        .collect()
}

#[test]
fn the_go_oracle_reports_physical_lines_despite_line_directives() {
    if !require_go() {
        return;
    }
    let checkout = TempDir::new().expect("checkout folder");
    std::fs::write(checkout.path().join("sample.go"), LINE_DIRECTIVES).expect("write sample.go");

    let records = run_go_oracle_on(checkout.path(), &["sample.go"]);

    assert_eq!(
        records,
        vec![json!({
            "path": "sample.go",
            "functions": [[6, 12, 2], [14, 22, 3]],
            "imports": ["fmt"]
        })]
    );
}
