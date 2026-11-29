use serde_json::json;

use super::*;
use crate::audit::AuditCategory;

#[test]
fn record_audit_population_isolates_findings_to_the_target_language_section() {
    let polyglot_report = json!({
        "source_sets": {
            "production": {
                "verbosity": {
                    "findings": [
                        {"path": "schema/users.sql", "line": 4, "rule": "redundant-where"},
                        {"path": "scripts/migrate.py", "line": 12, "rule": "else-after-return"}
                    ]
                },
                "orphan_files": {
                    "findings": [
                        {"path": "schema/unused.sql", "kind": "unreferenced"},
                        {"path": "scripts/dead.py", "kind": "unreferenced"}
                    ]
                }
            }
        },
        "languages": {
            "sql": {
                "source_sets": {
                    "production": {
                        "verbosity": {
                            "findings": [
                                {"path": "schema/users.sql", "line": 4, "rule": "redundant-where"}
                            ]
                        },
                        "orphan_files": {
                            "findings": [
                                {"path": "schema/unused.sql", "kind": "unreferenced"}
                            ]
                        }
                    }
                }
            },
            "python": {
                "source_sets": {
                    "production": {
                        "verbosity": {
                            "findings": [
                                {"path": "scripts/migrate.py", "line": 12, "rule": "else-after-return"}
                            ]
                        },
                        "orphan_files": {
                            "findings": [
                                {"path": "scripts/dead.py", "kind": "unreferenced"}
                            ]
                        }
                    }
                }
            }
        }
    });

    let mut population = AuditPopulation::default();
    record_audit_population(
        &mut population,
        "sql",
        "owner/polyglot",
        &"a".repeat(40),
        &polyglot_report,
        &[],
    );
    let samples = population.draw(10);
    let flagged = samples
        .iter()
        .find(|sample| sample.category == AuditCategory::FlaggedLines)
        .expect("flagged sample");
    let orphans = samples
        .iter()
        .find(|sample| sample.category == AuditCategory::OrphanFiles)
        .expect("orphan sample");

    assert_eq!(
        flagged.items,
        vec!["owner/polyglot schema/users.sql:4 redundant-where".to_owned()]
    );
    assert_eq!(
        orphans.items,
        vec!["owner/polyglot schema/unused.sql unreferenced".to_owned()]
    );
}
