use std::collections::HashSet;

use super::{
    RelativeFileResolution, has_known_secret_token, is_secret_literal_value,
    is_sensitive_secret_name, resolve_relative_file,
};

#[test]
fn resolve_relative_file_never_returns_empty_external_sentinel() {
    let files: HashSet<String> = ["src/app.php", "src/helper.php", "vendor/autoload.php"]
        .into_iter()
        .map(str::to_owned)
        .collect();

    assert_eq!(
        resolve_relative_file(&files, "src/app.php", "../vendor/autoload.php", true),
        RelativeFileResolution::Ignored
    );
    assert_eq!(
        resolve_relative_file(&files, "src/app.php", "./app.php", false),
        RelativeFileResolution::Ignored
    );
    assert_eq!(
        resolve_relative_file(&files, "src/app.php", "./helper.php", false),
        RelativeFileResolution::Resolved("src/helper.php".to_owned())
    );
    assert!(matches!(
        resolve_relative_file(&files, "src/app.php", "./missing.php", false),
        RelativeFileResolution::Unresolved(_)
    ));
    assert!(matches!(
        resolve_relative_file(&files, "src/app.php", "/etc/passwd", false),
        RelativeFileResolution::Unresolved(_)
    ));
    assert!(matches!(
        resolve_relative_file(&files, "src/app.php", "../../outside.php", false),
        RelativeFileResolution::Unresolved(_)
    ));
}

#[test]
fn secret_scanning_helpers_detect_secrets_and_reject_placeholders() {
    assert!(is_sensitive_secret_name("DB_PASSWORD"));
    assert!(!is_sensitive_secret_name("PASSWORD_FILE"));
    assert!(!is_sensitive_secret_name("TOKEN_TYPE"));

    assert!(is_secret_literal_value("hunter2hunter2"));
    assert!(!is_secret_literal_value("changeme"));
    assert!(!is_secret_literal_value("C:\\secrets\\db.txt"));
    assert!(!is_secret_literal_value("/run/secrets/db"));
    assert!(!is_secret_literal_value("12345678"));

    let ghp = format!("{}{}", "ghp_", "1234567890abcdef1234567890");
    let aws = format!("{}{}", "AKIA", "IOSFODNN7EXAMPLE");
    assert!(has_known_secret_token(&ghp));
    assert!(has_known_secret_token(&aws));
    assert!(!has_known_secret_token("task-scheduler-worker-main"));
}
