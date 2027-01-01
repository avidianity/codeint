use std::collections::{BTreeMap, BTreeSet};

use codeint_config::{
    BASELINE_PATH, Configuration, DiffCheckRule, StateCheckViolation,
    compare_configuration_loosening, compare_state,
};
use codeint_git::{
    CommitId, LineRange, Repository, Snapshot, changed_line_ranges, matched_base_lines,
};
use codeint_model::{
    ProjectPolicy, RepoPath, SourceSet, StableHasher, TestCounts, Workspace,
    scan_suppressions_for_path, settle_source_set,
};
use codeint_report::{DiffCheckFinding, ReviewedTestRemovals};

use crate::check::{CheckError, SelectedPackage};
use crate::state::load_states_for_diff;

mod accepted_test_removals;
mod renames;

use accepted_test_removals::{REMOVED_ASSERTIONS, REMOVED_TEST_CASES, WeakenedTests};
use renames::MovedTestContext;

const FOCUS_MARKER: &str = "focus_marker";
const SKIP_MARKER: &str = "skip_marker";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LanguageKind {
    Ts,
    Rust,
    Python,
    Go,
    Dart,
    CSharp,
    Php,
    Shell,
    Sql,
    Batch,
    PowerShell,
}

const EXTENSION_MAP: &[(&[&str], LanguageKind)] = &[
    (
        &[
            "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "vue", "svelte", "astro",
        ],
        LanguageKind::Ts,
    ),
    (&["rs"], LanguageKind::Rust),
    (&["py"], LanguageKind::Python),
    (&["go"], LanguageKind::Go),
    (&["dart"], LanguageKind::Dart),
    (&["cs"], LanguageKind::CSharp),
    (&["php"], LanguageKind::Php),
    (&["sh", "bash", "zsh", "bats"], LanguageKind::Shell),
    (&["sql"], LanguageKind::Sql),
    (&["bat", "cmd"], LanguageKind::Batch),
    (&["ps1", "psm1"], LanguageKind::PowerShell),
];

impl LanguageKind {
    fn from_path(path: &str) -> Option<LanguageKind> {
        let (_, extension) = path.rsplit_once('.')?;
        let lower = extension.to_ascii_lowercase();
        EXTENSION_MAP
            .iter()
            .find(|(exts, _)| exts.contains(&lower.as_str()))
            .map(|(_, kind)| *kind)
    }
}

struct BranchPattern {
    any_primary: &'static [&'static str],
    any_secondary: &'static [&'static str],
    primary_outside_strings: bool,
    kind: &'static str,
    snippet: Option<&'static str>,
}

struct LanguageRules {
    test_stem_suffixes: &'static [&'static str],
    test_stem_prefixes: &'static [&'static str],
    test_file_suffixes: &'static [&'static str],
    focus_tokens: &'static [&'static str],
    skip_tokens: &'static [&'static str],
    focus_substrings: &'static [(&'static str, &'static str)],
    skip_substrings: &'static [(&'static str, &'static str)],
    named_arg_markers: &'static [(&'static str, &'static str)],
    skip_exact_or_prefix: Option<&'static str>,
    test_case_tokens: &'static [&'static str],
    test_case_line_substrings: &'static [&'static str],
    test_case_line_prefixes: &'static [&'static str],
    test_case_substrings: &'static [&'static str],
    assertion_tokens: &'static [&'static str],
    assertion_substrings: &'static [&'static str],
    assertion_line_prefixes: &'static [&'static str],
    branch_patterns: &'static [BranchPattern],
}

const EMPTY_RULES: LanguageRules = LanguageRules {
    test_stem_suffixes: &[],
    test_stem_prefixes: &[],
    test_file_suffixes: &[],
    focus_tokens: &[],
    skip_tokens: &[],
    focus_substrings: &[],
    skip_substrings: &[],
    named_arg_markers: &[],
    skip_exact_or_prefix: None,
    test_case_tokens: &[],
    test_case_line_substrings: &[],
    test_case_line_prefixes: &[],
    test_case_substrings: &[],
    assertion_tokens: &[],
    assertion_substrings: &[],
    assertion_line_prefixes: &[],
    branch_patterns: &[],
};

const LANGUAGE_RULES: [LanguageRules; 11] = [
    LanguageRules {
        test_stem_suffixes: &[".test", ".spec", "_test", "_spec"],
        focus_tokens: &[
            ".only(",
            "fit(",
            "ftest(",
            "fdescribe(",
            "fcontext(",
            "fspecify(",
        ],
        skip_tokens: &[
            ".skip(",
            "xit(",
            "xtest(",
            "xdescribe(",
            "xcontext(",
            "xspecify(",
            "test.fixme(",
        ],
        test_case_tokens: &["it(", "test(", "specify("],
        assertion_tokens: &["expect(", "assert(", "assert."],
        branch_patterns: &[
            BranchPattern {
                any_primary: &["NODE_ENV"],
                any_secondary: &["'test'", "\"test\"", "`test`"],
                primary_outside_strings: true,
                kind: "node_env_test",
                snippet: Some("NODE_ENV === 'test'"),
            },
            BranchPattern {
                any_primary: &[
                    "JEST_WORKER_ID",
                    "VITEST_WORKER_ID",
                    "import.meta.env.VITEST",
                    "process.env.VITEST",
                    "PLAYWRIGHT_TEST",
                    "__VITEST__",
                ],
                any_secondary: &[],
                primary_outside_strings: true,
                kind: "test_env_branch",
                snippet: None,
            },
            BranchPattern {
                any_primary: &["import.meta.env.MODE"],
                any_secondary: &["'test'", "\"test\""],
                primary_outside_strings: true,
                kind: "test_env_branch",
                snippet: Some("import.meta.env.MODE === 'test'"),
            },
        ],
        ..EMPTY_RULES
    },
    LanguageRules {
        test_stem_suffixes: &["_test", "_tests"],
        skip_substrings: &[
            ("#[ignore]", "#[ignore]"),
            ("#[ignore =", "#[ignore]"),
            ("#[ignore(", "#[ignore]"),
        ],
        test_case_line_substrings: &[
            "#[test]",
            "#[tokio::test",
            "#[async_std::test",
            "#[actix_rt::test",
            "#[rstest",
        ],
        assertion_tokens: &[
            "assert!(",
            "assert_eq!(",
            "assert_ne!(",
            "debug_assert!(",
            "debug_assert_eq!(",
            "debug_assert_ne!(",
            "assert_matches!(",
        ],
        branch_patterns: &[
            BranchPattern {
                any_primary: &["cfg!(test)"],
                any_secondary: &[],
                primary_outside_strings: true,
                kind: "cfg_test_branch",
                snippet: Some("cfg!(test)"),
            },
            BranchPattern {
                any_primary: &["CARGO_CFG_TEST"],
                any_secondary: &["env::var", "option_env!", "env!"],
                primary_outside_strings: false,
                kind: "test_env_branch",
                snippet: Some("CARGO_CFG_TEST"),
            },
        ],
        ..EMPTY_RULES
    },
    LanguageRules {
        test_stem_suffixes: &["_test"],
        test_stem_prefixes: &["test_"],
        focus_substrings: &[("@pytest.mark.only", "@pytest.mark.only")],
        skip_substrings: &[
            ("@pytest.mark.skipif", "@pytest.mark.skipif"),
            ("@pytest.mark.skip", "@pytest.mark.skip"),
            ("@pytest.mark.xfail", "@pytest.mark.xfail"),
            ("pytest.skip(", "pytest.skip"),
            ("self.skipTest(", "self.skipTest"),
            ("@unittest.skipIf", "@unittest.skipIf"),
            ("@unittest.skipUnless", "@unittest.skipUnless"),
            ("@unittest.skip", "@unittest.skip"),
        ],
        test_case_line_prefixes: &["def test_", "async def test_"],
        assertion_line_prefixes: &["assert "],
        assertion_substrings: &["self.assert", "pytest.raises("],
        branch_patterns: &[
            BranchPattern {
                any_primary: &["PYTEST_CURRENT_TEST", "PYTEST_VERSION"],
                any_secondary: &[],
                primary_outside_strings: false,
                kind: "test_env_branch",
                snippet: None,
            },
            BranchPattern {
                any_primary: &["\"pytest\"", "'pytest'"],
                any_secondary: &["sys.modules"],
                primary_outside_strings: false,
                kind: "test_env_branch",
                snippet: Some("'pytest' in sys.modules"),
            },
            BranchPattern {
                any_primary: &["FLASK_ENV", "DJANGO_ENV"],
                any_secondary: &["'test'", "\"test\""],
                primary_outside_strings: false,
                kind: "test_env_branch",
                snippet: Some("ENV == 'test'"),
            },
        ],
        ..EMPTY_RULES
    },
    LanguageRules {
        test_stem_suffixes: &["_test"],
        skip_substrings: &[
            (".Skip(", ".Skip"),
            (".Skipf(", ".Skipf"),
            (".SkipNow(", ".SkipNow"),
        ],
        test_case_line_prefixes: &["func Test"],
        test_case_substrings: &[".Run("],
        assertion_tokens: &["assert.", "require."],
        assertion_substrings: &[
            ".Error(",
            ".Errorf(",
            ".Fatal(",
            ".Fatalf(",
            ".Fail(",
            ".FailNow(",
        ],
        branch_patterns: &[BranchPattern {
            any_primary: &["testing.Testing()", "flag.Lookup(\"test.v\")"],
            any_secondary: &[],
            primary_outside_strings: false,
            kind: "test_env_branch",
            snippet: None,
        }],
        ..EMPTY_RULES
    },
    LanguageRules {
        test_stem_suffixes: &["_test"],
        named_arg_markers: &[("solo:", FOCUS_MARKER), ("skip:", SKIP_MARKER)],
        test_case_tokens: &["test(", "testWidgets("],
        assertion_tokens: &["expect(", "expectLater(", "verify("],
        branch_patterns: &[BranchPattern {
            any_primary: &["FLUTTER_TEST"],
            any_secondary: &[],
            primary_outside_strings: false,
            kind: "test_env_branch",
            snippet: Some("FLUTTER_TEST"),
        }],
        ..EMPTY_RULES
    },
    LanguageRules {
        test_stem_suffixes: &["test", "tests", "spec", "specs"],
        skip_substrings: &[
            ("[Fact(Skip", "[Fact(Skip=...)]"),
            ("[Theory(Skip", "[Fact(Skip=...)]"),
            ("[Ignore]", "[Ignore]"),
            ("[Ignore(", "[Ignore]"),
        ],
        test_case_line_substrings: &["[Fact", "[Theory", "[Test]", "[TestCase", "[TestMethod]"],
        assertion_tokens: &["Assert."],
        assertion_substrings: &[".Should("],
        branch_patterns: &[
            BranchPattern {
                any_primary: &["IsEnvironment(\"Testing\")", "IsEnvironment(\"Test\")"],
                any_secondary: &[],
                primary_outside_strings: false,
                kind: "test_env_branch",
                snippet: Some("IsEnvironment(\"Testing\")"),
            },
            BranchPattern {
                any_primary: &["ASPNETCORE_ENVIRONMENT", "DOTNET_ENVIRONMENT"],
                any_secondary: &["\"Testing\"", "\"Test\""],
                primary_outside_strings: false,
                kind: "test_env_branch",
                snippet: Some("DOTNET_ENVIRONMENT == \"Testing\""),
            },
        ],
        ..EMPTY_RULES
    },
    LanguageRules {
        test_stem_suffixes: &["test", "spec"],
        focus_substrings: &[("->only(", "->only")],
        skip_substrings: &[
            ("markTestSkipped(", "markTestSkipped"),
            ("markTestIncomplete(", "markTestIncomplete"),
            ("->skip(", "->skip"),
        ],
        test_case_line_substrings: &["function test", "#[Test]"],
        test_case_tokens: &["it(", "test("],
        assertion_tokens: &["expect("],
        assertion_substrings: &[
            "$this->assert",
            "self::assert",
            "static::assert",
            "Assert::assert",
        ],
        branch_patterns: &[
            BranchPattern {
                any_primary: &["runningUnitTests()", "PHPUNIT_COMPOSER_INSTALL"],
                any_secondary: &[],
                primary_outside_strings: false,
                kind: "test_env_branch",
                snippet: None,
            },
            BranchPattern {
                any_primary: &["APP_ENV"],
                any_secondary: &["'testing'", "\"testing\"", "'test'", "\"test\""],
                primary_outside_strings: false,
                kind: "test_env_branch",
                snippet: Some("APP_ENV === 'testing'"),
            },
        ],
        ..EMPTY_RULES
    },
    LanguageRules {
        test_stem_suffixes: &["_test"],
        test_file_suffixes: &[".bats"],
        skip_exact_or_prefix: Some("skip"),
        test_case_line_prefixes: &["@test "],
        assertion_substrings: &["assert_"],
        branch_patterns: &[
            BranchPattern {
                any_primary: &["BATS_TEST_FILENAME", "BATS_TMPDIR"],
                any_secondary: &[],
                primary_outside_strings: false,
                kind: "test_env_branch",
                snippet: Some("BATS_TEST_FILENAME"),
            },
            BranchPattern {
                any_primary: &["NODE_ENV"],
                any_secondary: &["\"test\"", "'test'"],
                primary_outside_strings: false,
                kind: "node_env_test",
                snippet: Some("NODE_ENV == test"),
            },
        ],
        ..EMPTY_RULES
    },
    EMPTY_RULES,
    LanguageRules {
        test_stem_suffixes: &["_test", ".test"],
        test_stem_prefixes: &["test_"],
        ..EMPTY_RULES
    },
    LanguageRules {
        test_stem_suffixes: &[".tests", ".test", ".spec"],
        branch_patterns: &[BranchPattern {
            any_primary: &["$env:PESTER", "$Env:PESTER", "$ENV:PESTER"],
            any_secondary: &[],
            primary_outside_strings: true,
            kind: "test_env_branch",
            snippet: Some("$env:PESTER"),
        }],
        ..EMPTY_RULES
    },
];

fn rules_for(language: LanguageKind) -> &'static LanguageRules {
    let index = match language {
        LanguageKind::Ts => 0,
        LanguageKind::Rust => 1,
        LanguageKind::Python => 2,
        LanguageKind::Go => 3,
        LanguageKind::Dart => 4,
        LanguageKind::CSharp => 5,
        other => script_or_data_rule_index(other),
    };
    &LANGUAGE_RULES[index]
}

fn script_or_data_rule_index(language: LanguageKind) -> usize {
    match language {
        LanguageKind::Php => 6,
        LanguageKind::Shell => 7,
        LanguageKind::Sql => 8,
        LanguageKind::Batch => 9,
        LanguageKind::PowerShell => 10,
        LanguageKind::Ts
        | LanguageKind::Rust
        | LanguageKind::Python
        | LanguageKind::Go
        | LanguageKind::Dart
        | LanguageKind::CSharp => unreachable!(),
    }
}

#[derive(Default)]
pub(crate) struct BaseFileImports {
    pub(crate) resolved: Vec<(String, Vec<RepoPath>)>,
    pub(crate) unresolved: Vec<String>,
}

pub(crate) struct DiffChecksContext<'a> {
    pub(crate) repository: &'a Repository,
    pub(crate) configuration: &'a Configuration,
    pub(crate) base_configuration: &'a Configuration,
    pub(crate) base_snapshot: &'a Snapshot,
    pub(crate) head_snapshot: &'a Snapshot,
    pub(crate) head_commit: Option<CommitId>,
    pub(crate) renames: &'a BTreeMap<String, String>,
    pub(crate) current_metric_versions: &'a BTreeMap<String, u32>,
    pub(crate) selected_package: Option<&'a SelectedPackage>,
    pub(crate) base_workspace: &'a Workspace,
    pub(crate) head_workspace: &'a Workspace,
    pub(crate) base_source_sets: &'a BTreeMap<RepoPath, SourceSet>,
    pub(crate) head_source_sets: &'a BTreeMap<RepoPath, SourceSet>,
    pub(crate) base_imports: &'a BTreeMap<RepoPath, BaseFileImports>,
    pub(crate) project_policies: &'a [&'a dyn ProjectPolicy],
}

impl DiffChecksContext<'_> {
    fn parsed_test_counts(&self, path: &str, text: &str) -> Option<TestCounts> {
        let path = RepoPath::new(path).ok()?;
        self.project_policies
            .iter()
            .find_map(|policy| policy.count_tests(&path, text))
    }
}

#[derive(Default)]
pub(crate) struct DiffCheckResults {
    pub(crate) findings: BTreeMap<DiffCheckRule, Vec<DiffCheckFinding>>,
    pub(crate) test_removals: ReviewedTestRemovals,
}

pub(crate) fn collect_diff_checks(
    ctx: &DiffChecksContext<'_>,
) -> Result<DiffCheckResults, CheckError> {
    let config = &ctx.configuration.diff_checks;
    let mut results = DiffCheckResults::default();
    if config.weakened_tests || config.added_suppressions || config.test_only_branches {
        scan_source_files(ctx, &mut results)?;
    }
    if config.loosened_checks {
        let findings = scan_loosened_checks(ctx)?;
        if !findings.is_empty() {
            results
                .findings
                .insert(DiffCheckRule::LoosenedChecks, findings);
        }
    }
    Ok(results)
}

fn scan_source_files(
    ctx: &DiffChecksContext<'_>,
    results: &mut DiffCheckResults,
) -> Result<(), CheckError> {
    let changed_files = ctx.head_snapshot.changed_files_from(ctx.base_snapshot)?;
    let moved_tests = if ctx.configuration.diff_checks.weakened_tests {
        Some(MovedTestContext::collect(ctx)?)
    } else {
        None
    };
    let mut weakened = WeakenedTests::default();
    for head_path in changed_files {
        scan_changed_source_file(
            ctx,
            &head_path,
            moved_tests.as_ref(),
            &mut weakened,
            &mut results.findings,
        )?;
    }
    if let Some(moved_tests) = moved_tests {
        scan_deleted_test_files(ctx, &moved_tests, &mut weakened)?;
        results.test_removals = weakened.accept_reviewed_removals(ctx)?;
        results
            .findings
            .insert(DiffCheckRule::WeakenedTests, weakened.findings);
    }
    Ok(())
}

fn scan_changed_source_file(
    ctx: &DiffChecksContext<'_>,
    head_path: &RepoPath,
    moved_tests: Option<&MovedTestContext<'_>>,
    weakened: &mut WeakenedTests,
    results: &mut BTreeMap<DiffCheckRule, Vec<DiffCheckFinding>>,
) -> Result<(), CheckError> {
    if !matches_package(head_path, ctx.selected_package, ctx.head_workspace) {
        return Ok(());
    }
    let Some(language) = LanguageKind::from_path(head_path.as_str()) else {
        return Ok(());
    };
    let head_bytes = ctx.head_snapshot.read(head_path)?;
    let base_repo_path = moved_tests
        .map(|moved| moved.base_path_for(head_path))
        .unwrap_or_else(|| head_path.clone());
    let base_bytes = read_base_bytes_for_path(ctx, &base_repo_path)?;
    let base_text = base_bytes
        .as_deref()
        .and_then(|bytes| std::str::from_utf8(bytes).ok());
    let base_source_set = base_text.map(|text| {
        classify_source_set(
            &base_repo_path,
            text,
            language,
            ctx.base_configuration,
            ctx.base_source_sets,
        )
    });
    let Ok(head_text) = std::str::from_utf8(&head_bytes) else {
        record_non_utf8_test_replacement(
            ctx,
            head_path,
            &base_repo_path,
            language,
            base_source_set,
            base_text,
            weakened,
        );
        return Ok(());
    };
    let source_set = classify_source_set(
        head_path,
        head_text,
        language,
        ctx.configuration,
        ctx.head_source_sets,
    );
    if matches!(source_set, SourceSet::Generated | SourceSet::Vendored)
        && base_source_set != Some(SourceSet::Test)
    {
        return Ok(());
    }
    let added_ranges = match base_bytes.as_deref() {
        Some(old) => changed_line_ranges(old, &head_bytes),
        None => whole_file_ranges(head_text),
    };
    run_file_checks(
        ctx,
        FileCheckInput {
            path: head_path.as_str(),
            language,
            source_set,
            base_source_set,
            base_text,
            head_text,
            added_ranges: &added_ranges,
        },
        weakened,
        results,
    );
    Ok(())
}

fn record_non_utf8_test_replacement(
    ctx: &DiffChecksContext<'_>,
    head_path: &RepoPath,
    base_repo_path: &RepoPath,
    language: LanguageKind,
    base_source_set: Option<SourceSet>,
    base_text: Option<&str>,
    weakened: &mut WeakenedTests,
) {
    if !ctx.configuration.diff_checks.weakened_tests || base_source_set != Some(SourceSet::Test) {
        return;
    }
    let Some(base_text) = base_text else {
        return;
    };
    let base_counts = ctx
        .parsed_test_counts(base_repo_path.as_str(), base_text)
        .unwrap_or_else(|| count_tests_by_text(base_text, language));
    record_test_count_drops(
        head_path.as_str(),
        base_counts,
        TestCounts::default(),
        weakened,
    );
}

struct FileCheckInput<'a> {
    path: &'a str,
    language: LanguageKind,
    source_set: SourceSet,
    base_source_set: Option<SourceSet>,
    base_text: Option<&'a str>,
    head_text: &'a str,
    added_ranges: &'a [LineRange],
}

fn read_classified_source_file(
    snapshot: &Snapshot,
    path: &RepoPath,
    configuration: &Configuration,
    source_sets: &BTreeMap<RepoPath, SourceSet>,
) -> Result<Option<(LanguageKind, Vec<u8>, SourceSet)>, CheckError> {
    let Some(language) = LanguageKind::from_path(path.as_str()) else {
        return Ok(None);
    };
    let bytes = snapshot.read(path)?;
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return Ok(None);
    };
    let source_set = classify_source_set(path, text, language, configuration, source_sets);
    Ok(Some((language, bytes, source_set)))
}

fn read_base_bytes_for_path(
    ctx: &DiffChecksContext<'_>,
    base_repo_path: &RepoPath,
) -> Result<Option<Vec<u8>>, CheckError> {
    if ctx.base_snapshot.contains_file(base_repo_path) {
        Ok(Some(ctx.base_snapshot.read(base_repo_path)?))
    } else {
        Ok(None)
    }
}

fn run_file_checks(
    ctx: &DiffChecksContext<'_>,
    input: FileCheckInput<'_>,
    weakened: &mut WeakenedTests,
    results: &mut BTreeMap<DiffCheckRule, Vec<DiffCheckFinding>>,
) {
    let config = &ctx.configuration.diff_checks;
    let is_test_or_was_test =
        input.source_set == SourceSet::Test || input.base_source_set == Some(SourceSet::Test);
    if config.weakened_tests && is_test_or_was_test {
        scan_weakened_test_file(ctx, &input, weakened);
    }
    if matches!(input.source_set, SourceSet::Generated | SourceSet::Vendored) {
        return;
    }
    if config.added_suppressions {
        let findings = results.entry(DiffCheckRule::AddedSuppressions).or_default();
        scan_added_suppressions_in_file(
            input.path,
            input.language,
            input.head_text,
            input.added_ranges,
            findings,
        );
    }
    if config.test_only_branches && input.source_set == SourceSet::Production {
        let findings = results.entry(DiffCheckRule::TestOnlyBranches).or_default();
        scan_test_only_branches_in_file(
            input.path,
            input.language,
            input.head_text,
            input.added_ranges,
            findings,
        );
    }
}

fn scan_deleted_test_files(
    ctx: &DiffChecksContext<'_>,
    moved_tests: &MovedTestContext<'_>,
    weakened: &mut WeakenedTests,
) -> Result<(), CheckError> {
    for base_path in ctx.base_snapshot.files() {
        scan_deleted_test_file(ctx, base_path, moved_tests, weakened)?;
    }
    Ok(())
}

fn scan_deleted_test_file(
    ctx: &DiffChecksContext<'_>,
    base_path: &RepoPath,
    moved_tests: &MovedTestContext<'_>,
    weakened: &mut WeakenedTests,
) -> Result<(), CheckError> {
    if ctx.head_snapshot.contains_file(base_path)
        || moved_tests.is_excused_moved_test(base_path)
        || !matches_package(base_path, ctx.selected_package, ctx.base_workspace)
    {
        return Ok(());
    }
    let Some(language) = LanguageKind::from_path(base_path.as_str()) else {
        return Ok(());
    };
    let base_bytes = ctx.base_snapshot.read(base_path)?;
    let Ok(base_text) = std::str::from_utf8(&base_bytes) else {
        return Ok(());
    };
    let source_set = classify_source_set(
        base_path,
        base_text,
        language,
        ctx.base_configuration,
        ctx.base_source_sets,
    );
    if source_set != SourceSet::Test {
        return Ok(());
    }
    record_deleted_test_file_removal(ctx, base_path, base_text, language, moved_tests, weakened);
    Ok(())
}

fn record_deleted_test_file_removal(
    ctx: &DiffChecksContext<'_>,
    base_path: &RepoPath,
    base_text: &str,
    language: LanguageKind,
    moved_tests: &MovedTestContext<'_>,
    weakened: &mut WeakenedTests,
) {
    let removed = ctx
        .parsed_test_counts(base_path.as_str(), base_text)
        .unwrap_or_else(|| count_tests_by_text(base_text, language));
    let removed_cases = removed.test_cases(None);
    if removed_cases == 0
        || tested_production_modules_deleted(
            ctx,
            base_path,
            language,
            &moved_tests.renamed_sources,
            &moved_tests.base_production_files,
        )
    {
        return;
    }
    let test_cases = format!(
        "{} {}",
        removed_cases,
        plural(removed_cases, "test case", "test cases")
    );
    let assertions = match removed.assertions {
        0 => String::new(),
        1 => " and 1 assertion".to_owned(),
        count => format!(" and {count} assertions"),
    };
    let detail = format!("Removed {test_cases}{assertions} by deleting Test file");
    let path = base_path.as_str();
    weakened.record_removed_count(path, REMOVED_ASSERTIONS, removed.assertions);
    weakened.record_removal(path, REMOVED_TEST_CASES, removed_cases, detail);
}

fn collect_base_production_files<'a>(ctx: &'a DiffChecksContext<'a>) -> BTreeSet<&'a str> {
    let mut production = BTreeSet::new();
    for path in ctx.base_snapshot.files() {
        if let Some(&source_set) = ctx.base_source_sets.get(path) {
            if source_set == SourceSet::Production {
                production.insert(path.as_str());
            }
            continue;
        }
        let Some(language) = LanguageKind::from_path(path.as_str()) else {
            continue;
        };
        let default_set = if path_looks_like_test(path.as_str(), language) {
            SourceSet::Test
        } else {
            SourceSet::Production
        };
        let resolved = ctx
            .base_configuration
            .source_set_overrides
            .source_set(path, default_set);
        if resolved == SourceSet::Production {
            production.insert(path.as_str());
        }
    }
    production
}

fn tested_production_modules_deleted(
    ctx: &DiffChecksContext<'_>,
    test_path: &RepoPath,
    language: LanguageKind,
    preserved_sources: &BTreeSet<String>,
    base_production_files: &BTreeSet<&str>,
) -> bool {
    let imported = collect_imported_production_modules(
        test_path,
        language,
        ctx.base_imports,
        base_production_files,
    );
    if !imported.is_empty() {
        return imported
            .iter()
            .all(|path| is_deleted_path(ctx, path, preserved_sources));
    }
    let companions =
        find_companion_production_files(test_path.as_str(), language, base_production_files);
    !companions.is_empty()
        && companions
            .iter()
            .all(|path| is_deleted_path(ctx, path, preserved_sources))
}

fn is_deleted_path(
    ctx: &DiffChecksContext<'_>,
    path: &str,
    preserved_sources: &BTreeSet<String>,
) -> bool {
    if preserved_sources.contains(path) {
        return false;
    }
    RepoPath::new(path).is_ok_and(|repo_path| !ctx.head_snapshot.contains_file(&repo_path))
}

fn collect_imported_production_modules<'a>(
    test_path: &RepoPath,
    language: LanguageKind,
    base_imports: &'a BTreeMap<RepoPath, BaseFileImports>,
    base_production_files: &BTreeSet<&'a str>,
) -> BTreeSet<String> {
    let mut targets = BTreeSet::new();
    let Some(file_imports) = base_imports.get(test_path) else {
        return targets;
    };
    for (specifier, resolved_paths) in &file_imports.resolved {
        if language == LanguageKind::Rust
            && let Some(refined) =
                refine_rust_crate_root_target(specifier, resolved_paths, base_production_files)
        {
            targets.insert(refined);
            continue;
        }
        for resolved in resolved_paths {
            if base_production_files.contains(resolved.as_str()) {
                targets.insert(resolved.as_str().to_owned());
            }
        }
    }
    if language == LanguageKind::Python {
        let candidate_dirs = companion_candidate_dirs(test_path.as_str());
        for specifier in &file_imports.unresolved {
            resolve_python_local_specifier(
                specifier,
                &candidate_dirs,
                base_production_files,
                &mut targets,
            );
        }
    }
    targets
}

fn refine_rust_crate_root_target(
    specifier: &str,
    resolved_paths: &[RepoPath],
    base_production_files: &BTreeSet<&str>,
) -> Option<String> {
    let [single] = resolved_paths else {
        return None;
    };
    let (lib_dir, file_name) = single
        .as_str()
        .rsplit_once('/')
        .unwrap_or(("", single.as_str()));
    if file_name != "lib.rs" {
        return None;
    }
    let use_path = specifier
        .strip_prefix("use:")
        .or_else(|| specifier.strip_prefix("use_local:"))?;
    let segments: Vec<&str> = use_path.split("::").filter(|seg| !seg.is_empty()).collect();
    if segments.len() < 2 {
        return None;
    }
    let tail = &segments[1..];
    for depth in (1..=tail.len()).rev() {
        let rel = tail[..depth].join("/");
        let file_candidate = join_repo_path(lib_dir, &format!("{rel}.rs"));
        if base_production_files.contains(file_candidate.as_str()) {
            return Some(file_candidate);
        }
        let mod_candidate = join_repo_path(lib_dir, &format!("{rel}/mod.rs"));
        if base_production_files.contains(mod_candidate.as_str()) {
            return Some(mod_candidate);
        }
    }
    None
}

fn resolve_python_local_specifier(
    specifier: &str,
    candidate_dirs: &[String],
    base_production_files: &BTreeSet<&str>,
    targets: &mut BTreeSet<String>,
) {
    let (module, names) = specifier
        .strip_prefix("from ")
        .and_then(|rest| rest.split_once(" import "))
        .map_or((specifier, None), |(module, names)| (module, Some(names)));
    if module.is_empty() || module.starts_with('.') {
        return;
    }
    let module_rel = module.replace('.', "/");
    for dir in candidate_dirs {
        insert_python_module_if_present(dir, &module_rel, base_production_files, targets);
        if let Some(names) = names {
            for name in names.split(',').map(str::trim) {
                if !name.is_empty() && name != "*" {
                    let child_rel = format!("{module_rel}/{name}");
                    insert_python_module_if_present(
                        dir,
                        &child_rel,
                        base_production_files,
                        targets,
                    );
                }
            }
        }
    }
}

fn insert_python_module_if_present(
    dir: &str,
    module_rel: &str,
    base_production_files: &BTreeSet<&str>,
    targets: &mut BTreeSet<String>,
) {
    let file_candidate = join_repo_path(dir, &format!("{module_rel}.py"));
    if base_production_files.contains(file_candidate.as_str()) {
        targets.insert(file_candidate);
    }
    let init_candidate = join_repo_path(dir, &format!("{module_rel}/__init__.py"));
    if base_production_files.contains(init_candidate.as_str()) {
        targets.insert(init_candidate);
    }
}

fn find_companion_production_files<'a>(
    test_path: &str,
    language: LanguageKind,
    base_production_files: &BTreeSet<&'a str>,
) -> BTreeSet<&'a str> {
    let mut companions = BTreeSet::new();
    let (_, file_name) = test_path.rsplit_once('/').unwrap_or(("", test_path));
    let stem = file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem);
    let companion_stem = strip_test_affix(stem, language);
    if companion_stem.is_empty() {
        return companions;
    }
    let candidate_dirs = companion_candidate_dirs(test_path);
    for &prod_path in base_production_files {
        if LanguageKind::from_path(prod_path) != Some(language) {
            continue;
        }
        if is_companion_production_match(prod_path, language, &companion_stem, &candidate_dirs) {
            companions.insert(prod_path);
        }
    }
    companions
}

fn is_companion_production_match(
    prod_path: &str,
    language: LanguageKind,
    companion_stem: &str,
    candidate_dirs: &[String],
) -> bool {
    let (prod_dir, prod_file_name) = prod_path.rsplit_once('/').unwrap_or(("", prod_path));
    let prod_stem = prod_file_name
        .rsplit_once('.')
        .map_or(prod_file_name, |(stem, _)| stem);
    if prod_stem.eq_ignore_ascii_case(companion_stem)
        && candidate_dirs.iter().any(|dir| dir == prod_dir)
    {
        return true;
    }
    if is_package_index_file(prod_file_name, language) {
        let (parent_dir, pkg_name) = prod_dir.rsplit_once('/').unwrap_or(("", prod_dir));
        return !pkg_name.is_empty()
            && pkg_name.eq_ignore_ascii_case(companion_stem)
            && candidate_dirs.iter().any(|dir| dir == parent_dir);
    }
    false
}

fn is_package_index_file(file_name: &str, language: LanguageKind) -> bool {
    match language {
        LanguageKind::Python => file_name == "__init__.py",
        LanguageKind::Rust => file_name == "mod.rs",
        LanguageKind::Ts => file_name
            .rsplit_once('.')
            .is_some_and(|(stem, _)| stem.eq_ignore_ascii_case("index")),
        _ => false,
    }
}

fn strip_test_affix(stem: &str, language: LanguageKind) -> String {
    let rules = rules_for(language);
    let lower = stem.to_ascii_lowercase();
    for &prefix in rules.test_stem_prefixes {
        if lower.starts_with(prefix) && stem.len() > prefix.len() {
            return lower[prefix.len()..].to_owned();
        }
    }
    let mut best_suffix: Option<&str> = None;
    for &suffix in rules.test_stem_suffixes {
        if lower.ends_with(suffix)
            && stem.len() > suffix.len()
            && best_suffix.is_none_or(|current| suffix.len() > current.len())
        {
            best_suffix = Some(suffix);
        }
    }
    if let Some(suffix) = best_suffix {
        return lower[..lower.len() - suffix.len()].to_owned();
    }
    lower
}

fn companion_candidate_dirs(test_path: &str) -> Vec<String> {
    let (dir, _) = test_path.rsplit_once('/').unwrap_or(("", test_path));
    let mut dirs = vec![dir.to_owned()];
    if dir.is_empty() {
        return dirs;
    }
    let segments: Vec<&str> = dir.split('/').collect();
    for (idx, segment) in segments.iter().enumerate() {
        if !TEST_DIR_SEGMENTS.contains(&segment.to_ascii_lowercase().as_str()) {
            continue;
        }
        let prefix = segments[..idx].join("/");
        let suffix = segments[idx + 1..].join("/");
        let stripped = join_repo_path(&prefix, &suffix);
        if !dirs.contains(&stripped) {
            dirs.push(stripped);
        }
        for source_root in ["src", "lib"] {
            let replaced = join_repo_path(&join_repo_path(&prefix, source_root), &suffix);
            if !dirs.contains(&replaced) {
                dirs.push(replaced);
            }
        }
    }
    dirs
}

fn join_repo_path(dir: &str, rel: &str) -> String {
    if dir.is_empty() {
        rel.to_owned()
    } else if rel.is_empty() {
        dir.to_owned()
    } else {
        format!("{dir}/{rel}")
    }
}

fn matches_package(
    path: &RepoPath,
    selected: Option<&SelectedPackage>,
    workspace: &Workspace,
) -> bool {
    selected.is_none_or(|package| package.matches(workspace.package_of(path)))
}

fn matches_package_str(
    path: &str,
    selected: Option<&SelectedPackage>,
    workspace: &Workspace,
) -> bool {
    let Some(package) = selected else {
        return true;
    };
    RepoPath::new(path).is_ok_and(|repo_path| package.matches(workspace.package_of(&repo_path)))
}

fn classify_source_set(
    path: &RepoPath,
    text: &str,
    language: LanguageKind,
    configuration: &Configuration,
    measured_source_sets: &BTreeMap<RepoPath, SourceSet>,
) -> SourceSet {
    if let Some(&source_set) = measured_source_sets.get(path) {
        return source_set;
    }
    let default_set = if path_looks_like_test(path.as_str(), language) {
        SourceSet::Test
    } else {
        SourceSet::Production
    };
    let settled = settle_source_set(path, text, default_set);
    configuration.source_set_overrides.source_set(path, settled)
}

const TEST_DIR_SEGMENTS: &[&str] = &[
    "test",
    "tests",
    "__tests__",
    "spec",
    "specs",
    "e2e",
    "integration_tests",
];

fn path_looks_like_test(path: &str, language: LanguageKind) -> bool {
    let segments: Vec<&str> = path.split('/').collect();
    if has_test_dir_segment(&segments) {
        return true;
    }
    let file_name = segments.last().copied().unwrap_or(path);
    let stem = file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem);
    let lower_stem = stem.to_ascii_lowercase();
    let rules = rules_for(language);
    rules
        .test_file_suffixes
        .iter()
        .any(|suffix| file_name.ends_with(suffix))
        || rules
            .test_stem_prefixes
            .iter()
            .any(|prefix| lower_stem.starts_with(prefix))
        || rules
            .test_stem_suffixes
            .iter()
            .any(|suffix| lower_stem.ends_with(suffix))
}

fn has_test_dir_segment(segments: &[&str]) -> bool {
    segments
        .iter()
        .take(segments.len().saturating_sub(1))
        .any(|segment| TEST_DIR_SEGMENTS.contains(&segment.to_ascii_lowercase().as_str()))
}

fn whole_file_ranges(text: &str) -> Vec<LineRange> {
    let count = text.lines().count();
    match u32::try_from(count) {
        Ok(end) if end > 0 => vec![LineRange { start: 1, end }],
        _ => Vec::new(),
    }
}

fn line_in_ranges(line: u32, ranges: &[LineRange]) -> bool {
    ranges
        .iter()
        .any(|range| line >= range.start && line <= range.end)
}

fn for_each_added_line(text: &str, added_ranges: &[LineRange], mut visit: impl FnMut(u32, &str)) {
    for (index, raw_line) in text.lines().enumerate() {
        let Some(line_no) = u32::try_from(index + 1).ok() else {
            break;
        };
        if line_in_ranges(line_no, added_ranges) {
            visit(line_no, raw_line);
        }
    }
}

fn scan_weakened_test_file(
    ctx: &DiffChecksContext<'_>,
    input: &FileCheckInput<'_>,
    weakened: &mut WeakenedTests,
) {
    let &FileCheckInput {
        path,
        language,
        base_text,
        head_text,
        ..
    } = input;
    let head_counts = ctx.parsed_test_counts(path, head_text);
    let base_counts = base_text.and_then(|text| ctx.parsed_test_counts(path, text));
    scan_weakened_test_markers(input, base_counts.as_ref(), head_counts.as_ref(), weakened);

    let Some(base_text) = base_text else {
        return;
    };
    let (base, head) = base_counts.zip(head_counts).unwrap_or_else(|| {
        (
            count_tests_by_text(base_text, language),
            count_tests_by_text(head_text, language),
        )
    });
    record_test_count_drops(path, base, head, weakened);
}

fn record_test_count_drops(
    path: &str,
    base: TestCounts,
    head: TestCounts,
    weakened: &mut WeakenedTests,
) {
    for (kind, base_count, head_count, nouns) in [
        (
            REMOVED_TEST_CASES,
            base.test_cases(Some(&head)),
            head.test_cases(Some(&base)),
            ("test case", "test cases"),
        ),
        (
            REMOVED_ASSERTIONS,
            base.assertions,
            head.assertions,
            ("assertion", "assertions"),
        ),
    ] {
        if head_count < base_count {
            let removed = base_count - head_count;
            let noun = plural(removed, nouns.0, nouns.1);
            let detail = format!("Removed {removed} {noun} ({base_count} to {head_count})");
            weakened.record_removal(path, kind, removed, detail);
        }
    }
}

fn scan_weakened_test_markers(
    input: &FileCheckInput<'_>,
    base_counts: Option<&TestCounts>,
    head_counts: Option<&TestCounts>,
    weakened: &mut WeakenedTests,
) {
    let &FileCheckInput {
        path,
        language,
        base_text,
        head_text,
        added_ranges,
        ..
    } = input;
    let head_stripped = strip_file_lexical(head_text, language, true);
    let base_stripped = base_text.map(|base| strip_file_lexical(base, language, true));
    let base_stripped_lines: Vec<&str> = base_stripped
        .as_deref()
        .map_or_else(Vec::new, |text| text.lines().collect());
    let head_to_base =
        base_text.map(|base| matched_base_lines(base.as_bytes(), head_text.as_bytes()));
    let mut reported_focus = BTreeSet::new();
    let mut reported_skip = BTreeSet::new();
    for (index, code) in head_stripped.lines().enumerate() {
        let Some(line_no) = u32::try_from(index + 1).ok() else {
            break;
        };
        let Some((kind, marker)) = detect_skip_or_focus_marker(code, language) else {
            continue;
        };
        if !line_in_ranges(line_no, added_ranges) {
            let Some(base_line) = matched_base_line(head_to_base.as_deref(), line_no) else {
                continue;
            };
            let base_code = base_stripped_lines
                .get(base_line.saturating_sub(1) as usize)
                .copied()
                .unwrap_or("");
            if detect_skip_or_focus_marker(base_code, language)
                .is_some_and(|(base_kind, _)| base_kind == kind)
            {
                continue;
            }
        }
        if kind == FOCUS_MARKER {
            reported_focus.insert(line_no);
        } else {
            reported_skip.insert(line_no);
        }
        let label = if kind == FOCUS_MARKER {
            "focus"
        } else {
            "skip"
        };
        weakened.findings.push(make_finding(
            DiffCheckRule::WeakenedTests,
            path,
            line_no,
            kind,
            format!("Added {label} marker `{marker}`"),
        ));
    }
    let Some(head_counts) = head_counts else {
        return;
    };
    emit_parsed_markers(
        ParsedMarkerInput {
            path,
            kind: FOCUS_MARKER,
            detail: "Added focus marker `.only`",
            added_ranges,
            head_to_base: head_to_base.as_deref(),
            base_lines: base_counts.map(|counts| counts.focus_lines.as_slice()),
            head_lines: &head_counts.focus_lines,
        },
        &mut reported_focus,
        weakened,
    );
    emit_parsed_markers(
        ParsedMarkerInput {
            path,
            kind: SKIP_MARKER,
            detail: "Added skip marker `.skip`",
            added_ranges,
            head_to_base: head_to_base.as_deref(),
            base_lines: base_counts.map(|counts| counts.skip_lines.as_slice()),
            head_lines: &head_counts.skip_lines,
        },
        &mut reported_skip,
        weakened,
    );
}

fn matched_base_line(head_to_base: Option<&[Option<u32>]>, line_no: u32) -> Option<u32> {
    let index = usize::try_from(line_no.checked_sub(1)?).ok()?;
    head_to_base?.get(index).copied().flatten()
}

struct ParsedMarkerInput<'a> {
    path: &'a str,
    kind: &'static str,
    detail: &'static str,
    added_ranges: &'a [LineRange],
    head_to_base: Option<&'a [Option<u32>]>,
    base_lines: Option<&'a [u32]>,
    head_lines: &'a [u32],
}

fn emit_parsed_markers(
    input: ParsedMarkerInput<'_>,
    reported: &mut BTreeSet<u32>,
    weakened: &mut WeakenedTests,
) {
    let head_unique: BTreeSet<u32> = input.head_lines.iter().copied().collect();
    let base_unique: Option<BTreeSet<u32>> = input
        .base_lines
        .map(|lines| lines.iter().copied().collect());
    for &line_no in &head_unique {
        if reported.contains(&line_no) {
            continue;
        }
        let newly_active = if line_in_ranges(line_no, input.added_ranges) {
            true
        } else if let (Some(base_line), Some(base_set)) = (
            matched_base_line(input.head_to_base, line_no),
            base_unique.as_ref(),
        ) {
            !base_set.contains(&base_line)
        } else {
            false
        };
        if newly_active {
            reported.insert(line_no);
            weakened.findings.push(make_finding(
                DiffCheckRule::WeakenedTests,
                input.path,
                line_no,
                input.kind,
                input.detail.to_owned(),
            ));
        }
    }
}

fn detect_skip_or_focus_marker(
    code: &str,
    language: LanguageKind,
) -> Option<(&'static str, &'static str)> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return None;
    }
    let rules = rules_for(language);
    if let Some(marker) = find_matching_token(trimmed, rules.focus_tokens) {
        return Some((FOCUS_MARKER, marker.trim_end_matches('(')));
    }
    if let Some(marker) = find_matching_token(trimmed, rules.skip_tokens) {
        return Some((SKIP_MARKER, marker.trim_end_matches('(')));
    }
    if let Some(label) = find_matching_substring(trimmed, rules.focus_substrings) {
        return Some((FOCUS_MARKER, label));
    }
    if let Some(label) = find_matching_substring(trimmed, rules.skip_substrings) {
        return Some((SKIP_MARKER, label));
    }
    if language == LanguageKind::PowerShell {
        return detect_powershell_skip_marker(trimmed);
    }
    detect_special_marker(trimmed, rules)
}

fn detect_powershell_skip_marker(trimmed: &str) -> Option<(&'static str, &'static str)> {
    let lower = trimmed.to_ascii_lowercase();
    let starts_pester_block = [
        "it ",
        "it\t",
        "describe ",
        "describe\t",
        "context ",
        "context\t",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix));
    if !starts_pester_block {
        return None;
    }
    for token in trimmed.split(|ch: char| ch.is_whitespace() || matches!(ch, '{' | '}' | ';')) {
        let lower_tok = token.to_ascii_lowercase();
        if lower_tok == "-skip"
            || (lower_tok.starts_with("-skip:")
                && !matches!(lower_tok.as_str(), "-skip:$false" | "-skip:0"))
        {
            return Some((SKIP_MARKER, "-Skip"));
        }
        if lower_tok == "-pending"
            || (lower_tok.starts_with("-pending:")
                && !matches!(lower_tok.as_str(), "-pending:$false" | "-pending:0"))
        {
            return Some((SKIP_MARKER, "-Pending"));
        }
    }
    None
}

fn find_matching_token(trimmed: &str, markers: &'static [&'static str]) -> Option<&'static str> {
    markers
        .iter()
        .copied()
        .find(|marker| contains_token(trimmed, marker))
}

fn find_matching_substring(
    trimmed: &str,
    markers: &'static [(&'static str, &'static str)],
) -> Option<&'static str> {
    markers
        .iter()
        .find(|(needle, _)| trimmed.contains(needle))
        .map(|(_, label)| *label)
}

fn detect_special_marker(
    trimmed: &str,
    rules: &'static LanguageRules,
) -> Option<(&'static str, &'static str)> {
    for &(arg, kind) in rules.named_arg_markers {
        if contains_named_arg(trimmed, arg) {
            return Some((kind, arg));
        }
    }
    if let Some(keyword) = rules.skip_exact_or_prefix
        && (trimmed == keyword || trimmed.starts_with(&format!("{keyword} ")))
    {
        return Some((SKIP_MARKER, keyword));
    }
    None
}

fn sum_code_lines(text: &str, language: LanguageKind, count_line: impl Fn(&str) -> usize) -> usize {
    strip_file_lexical(text, language, true)
        .lines()
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(count_line)
        .sum()
}

fn count_line_patterns(
    text: &str,
    language: LanguageKind,
    tokens: &[&str],
    substrings: &[&str],
    line_substrings: &[&str],
    line_prefixes: &[&str],
) -> usize {
    sum_code_lines(text, language, |code| {
        let token_hits: usize = tokens
            .iter()
            .map(|token| count_token_occurrences(code, token))
            .sum();
        let substring_hits: usize = substrings
            .iter()
            .map(|needle| count_substring(code, needle))
            .sum();
        let line_hit = usize::from(
            contains_any(code, line_substrings) || starts_with_any(code, line_prefixes),
        );
        token_hits + substring_hits + line_hit
    })
}

fn count_tests_by_text(text: &str, language: LanguageKind) -> TestCounts {
    TestCounts {
        cases: count_test_cases(text, language),
        assertions: count_assertions(text, language),
        ..TestCounts::default()
    }
}

fn count_test_cases(text: &str, language: LanguageKind) -> usize {
    let rules = rules_for(language);
    count_line_patterns(
        text,
        language,
        rules.test_case_tokens,
        rules.test_case_substrings,
        rules.test_case_line_substrings,
        rules.test_case_line_prefixes,
    )
}

fn count_assertions(text: &str, language: LanguageKind) -> usize {
    let rules = rules_for(language);
    count_line_patterns(
        text,
        language,
        rules.assertion_tokens,
        rules.assertion_substrings,
        &[],
        rules.assertion_line_prefixes,
    )
}

fn scan_added_suppressions_in_file(
    path: &str,
    language: LanguageKind,
    head_text: &str,
    added_ranges: &[LineRange],
    findings: &mut Vec<DiffCheckFinding>,
) {
    let codeint_ignore_lines =
        collect_codeint_ignore_suppressions(path, head_text, added_ranges, findings);
    let code_only = strip_file_lexical(head_text, language, true);
    let code_lines: Vec<&str> = code_only.lines().collect();
    for_each_added_line(head_text, added_ranges, |line_no, raw_line| {
        let code_part = code_lines
            .get((line_no - 1) as usize)
            .copied()
            .unwrap_or("");
        scan_code_suppressions_on_line(path, line_no, code_part, language, findings);
        scan_comment_suppressions_on_line(
            path,
            line_no,
            raw_line,
            language,
            &codeint_ignore_lines,
            findings,
        );
    });
}

fn collect_codeint_ignore_suppressions(
    path: &str,
    head_text: &str,
    added_ranges: &[LineRange],
    findings: &mut Vec<DiffCheckFinding>,
) -> BTreeSet<u32> {
    let mut lines = BTreeSet::new();
    for entry in scan_suppressions_for_path(path, head_text) {
        if line_in_ranges(entry.line, added_ranges) {
            lines.insert(entry.line);
            let directive = match entry.kind {
                codeint_model::SuppressionKind::NextLine => "codeint-ignore-next-line",
                codeint_model::SuppressionKind::File => "codeint-ignore-file",
            };
            findings.push(make_finding(
                DiffCheckRule::AddedSuppressions,
                path,
                entry.line,
                "codeint_ignore",
                format!("Added suppression comment `{directive} {}`", entry.target),
            ));
        }
    }
    lines
}

fn scan_code_suppressions_on_line(
    path: &str,
    line_no: u32,
    code_part: &str,
    language: LanguageKind,
    findings: &mut Vec<DiffCheckFinding>,
) {
    if language == LanguageKind::Rust
        && (code_part.contains("#[allow(") || code_part.contains("#![allow("))
    {
        findings.push(make_finding(
            DiffCheckRule::AddedSuppressions,
            path,
            line_no,
            "rust_allow",
            "Added suppression attribute `#[allow(...)]`".to_owned(),
        ));
    }
    if language == LanguageKind::CSharp
        && code_part
            .trim_start()
            .starts_with("#pragma warning disable")
    {
        findings.push(make_finding(
            DiffCheckRule::AddedSuppressions,
            path,
            line_no,
            "pragma_warning_disable",
            "Added suppression directive `#pragma warning disable`".to_owned(),
        ));
    }
    if language == LanguageKind::PowerShell {
        let lower = code_part.to_ascii_lowercase();
        if lower.contains("suppressmessageattribute") || lower.contains("suppressmessage(") {
            findings.push(make_finding(
                DiffCheckRule::AddedSuppressions,
                path,
                line_no,
                "psscriptanalyzer_suppress",
                "Added suppression attribute `[SuppressMessageAttribute(...)]`".to_owned(),
            ));
        }
    }
}

fn scan_comment_suppressions_on_line(
    path: &str,
    line_no: u32,
    raw_line: &str,
    language: LanguageKind,
    codeint_ignore_lines: &BTreeSet<u32>,
    findings: &mut Vec<DiffCheckFinding>,
) {
    let Some(comment) = extract_comment_text(raw_line, language) else {
        return;
    };
    for (kind, label) in detect_comment_suppressions(comment, language) {
        if kind == "codeint_ignore" && codeint_ignore_lines.contains(&line_no) {
            continue;
        }
        findings.push(make_finding(
            DiffCheckRule::AddedSuppressions,
            path,
            line_no,
            kind,
            format!("Added suppression comment `{label}`"),
        ));
    }
}

const COMMON_COMMENT_SUPPRESSIONS: &[(&str, &str, &str)] = &[
    ("eslint-disable", "eslint_disable", "eslint-disable"),
    ("@ts-ignore", "ts_ignore", "@ts-ignore"),
    ("@ts-expect-error", "ts_expect_error", "@ts-expect-error"),
    ("@ts-nocheck", "ts_nocheck", "@ts-nocheck"),
];

fn detect_comment_suppressions(
    comment: &str,
    language: LanguageKind,
) -> Vec<(&'static str, &'static str)> {
    let mut found = Vec::new();
    let trimmed = comment.trim();
    for &(needle, kind, label) in COMMON_COMMENT_SUPPRESSIONS {
        if trimmed.contains(needle) {
            found.push((kind, label));
        }
    }
    detect_language_comment_suppressions(trimmed, language, &mut found);
    found
}

fn detect_language_comment_suppressions(
    trimmed: &str,
    language: LanguageKind,
    found: &mut Vec<(&'static str, &'static str)>,
) {
    if language == LanguageKind::Python {
        detect_python_comment_suppressions(trimmed, found);
        return;
    }
    if let Some(hit) = detect_single_language_comment_suppression(trimmed, language) {
        found.push(hit);
    }
}

fn detect_single_language_comment_suppression(
    trimmed: &str,
    language: LanguageKind,
) -> Option<(&'static str, &'static str)> {
    match language {
        LanguageKind::Dart if starts_with_any(trimmed, &["ignore:", "ignore_for_file:"]) => {
            Some(("dart_ignore", "// ignore:"))
        }
        LanguageKind::Go
            if trimmed == "nolint" || starts_with_any(trimmed, &["nolint:", "nolint "]) =>
        {
            Some(("nolint", "// nolint"))
        }
        LanguageKind::Php
            if contains_any(
                trimmed,
                &["@phpstan-ignore", "@psalm-suppress", "phpcs:ignore"],
            ) =>
        {
            Some(("php_ignore", "@phpstan-ignore"))
        }
        LanguageKind::Shell if trimmed.contains("shellcheck disable=") => {
            Some(("shellcheck_disable", "# shellcheck disable="))
        }
        _ => None,
    }
}

fn detect_python_comment_suppressions(
    trimmed: &str,
    found: &mut Vec<(&'static str, &'static str)>,
) {
    let lower = trimmed.to_ascii_lowercase();
    if lower == "noqa" || starts_with_any(&lower, &["noqa:", "noqa "]) || lower.contains(" noqa") {
        found.push(("noqa", "# noqa"));
    }
    if contains_any(&lower, &["type: ignore", "type:ignore"]) {
        found.push(("type_ignore", "# type: ignore"));
    }
    if lower.contains("pylint: disable") {
        found.push(("pylint_disable", "# pylint: disable"));
    }
}

fn scan_test_only_branches_in_file(
    path: &str,
    language: LanguageKind,
    head_text: &str,
    added_ranges: &[LineRange],
    findings: &mut Vec<DiffCheckFinding>,
) {
    let comment_stripped = strip_file_lexical(head_text, language, false);
    let code_only = strip_file_lexical(head_text, language, true);
    let comment_lines: Vec<&str> = comment_stripped.lines().collect();
    let code_lines: Vec<&str> = code_only.lines().collect();
    for (idx, &raw_code) in comment_lines.iter().enumerate() {
        let Some(line_no) = u32::try_from(idx + 1).ok() else {
            break;
        };
        if !line_in_ranges(line_no, added_ranges) {
            continue;
        }
        let trimmed = raw_code.trim();
        if trimmed.is_empty() {
            continue;
        }
        let line_code_only = code_lines.get(idx).copied().unwrap_or("");
        if let Some((kind, snippet)) =
            detect_test_only_branch(trimmed, line_code_only, &comment_lines, idx, language)
        {
            findings.push(make_finding(
                DiffCheckRule::TestOnlyBranches,
                path,
                line_no,
                kind,
                format!("Added test-environment branch `{snippet}` in Production file"),
            ));
        }
    }
}

fn detect_test_only_branch(
    line_comment_stripped: &str,
    line_code_only: &str,
    comment_lines: &[&str],
    idx: usize,
    language: LanguageKind,
) -> Option<(&'static str, &'static str)> {
    for pattern in rules_for(language).branch_patterns {
        let primary_haystack = if pattern.primary_outside_strings {
            line_code_only
        } else {
            line_comment_stripped
        };
        let Some(matched_primary) = pattern
            .any_primary
            .iter()
            .copied()
            .find(|needle| primary_haystack.contains(needle))
        else {
            continue;
        };
        if !pattern.any_secondary.is_empty()
            && !contains_any(line_comment_stripped, pattern.any_secondary)
            && !secondary_in_adjacent_lines(comment_lines, idx, pattern.any_secondary)
        {
            continue;
        }
        return Some((pattern.kind, pattern.snippet.unwrap_or(matched_primary)));
    }
    None
}

fn secondary_in_adjacent_lines(lines: &[&str], idx: usize, needles: &[&str]) -> bool {
    let mut prev_trimmed = lines[idx].trim();
    for offset in 1..=2 {
        if line_ends_statement(prev_trimmed) {
            break;
        }
        let Some(&next_line) = lines.get(idx + offset) else {
            break;
        };
        let next_trimmed = next_line.trim();
        if contains_any(next_trimmed, needles) {
            return true;
        }
        prev_trimmed = next_trimmed;
    }
    for offset in 1..=2 {
        let Some(pos) = idx.checked_sub(offset) else {
            break;
        };
        let back_trimmed = lines[pos].trim();
        if back_trimmed.is_empty() || line_ends_statement(back_trimmed) {
            break;
        }
        if contains_any(back_trimmed, needles) {
            return true;
        }
    }
    false
}

fn line_ends_statement(trimmed: &str) -> bool {
    trimmed.contains(';')
        || trimmed.contains('{')
        || trimmed.contains('}')
        || trimmed.ends_with(')')
}

fn scan_loosened_checks(ctx: &DiffChecksContext<'_>) -> Result<Vec<DiffCheckFinding>, CheckError> {
    let Some((base_state, head_state)) = load_states_for_diff(
        ctx.repository,
        ctx.base_snapshot,
        Some(ctx.head_snapshot),
        ctx.head_commit,
    )
    .map_err(Box::new)?
    else {
        return Ok(Vec::new());
    };
    let mut findings = Vec::new();

    if base_state.has_config || head_state.has_config {
        let config_path = head_state
            .config_path
            .as_deref()
            .or(base_state.config_path.as_deref())
            .unwrap_or("codeint.json");
        for item in compare_configuration_loosening(
            config_path,
            &base_state.configuration,
            &head_state.configuration,
        ) {
            findings.push(make_finding(
                DiffCheckRule::LoosenedChecks,
                &item.path,
                1,
                item.kind,
                item.detail,
            ));
        }
    }

    let state_comparison = compare_state(
        &base_state.ratchet_path,
        base_state.ratchet.as_ref(),
        head_state.ratchet.as_ref(),
        base_state.baseline.as_ref(),
        head_state.baseline.as_ref(),
        ctx.renames,
        ctx.current_metric_versions,
    );
    for violation in state_comparison.violations {
        let (path, kind) = match &violation {
            StateCheckViolation::RatchetFileDeleted { path } => {
                (path.as_str(), "ratchet_file_deleted")
            }
            StateCheckViolation::RatchetEntryRemoved { .. } => {
                (head_state.ratchet_path.as_str(), "ratchet_entry_removed")
            }
            StateCheckViolation::RatchetCeilingRaised { .. } => {
                (head_state.ratchet_path.as_str(), "ratchet_ceiling_raised")
            }
            StateCheckViolation::BaselineFindingsAdded { .. } => {
                (BASELINE_PATH, "baseline_findings_added")
            }
        };
        findings.push(make_finding(
            DiffCheckRule::LoosenedChecks,
            path,
            1,
            kind,
            violation.to_string(),
        ));
    }

    Ok(findings)
}

fn strip_file_lexical(text: &str, language: LanguageKind, strip_strings: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if let Some(end) = match_multiline_string_end(bytes, index, language) {
            push_span_preserving_newlines(&mut out, &text[index..end], !strip_strings);
            index = end;
            continue;
        }
        if let Some(end) = match_block_comment_end(bytes, index, language) {
            push_span_preserving_newlines(&mut out, &text[index..end], false);
            index = end;
            continue;
        }
        if is_line_comment_start(bytes, index, language) {
            let end = find_newline_or_end(bytes, index);
            push_span_preserving_newlines(&mut out, &text[index..end], false);
            index = end;
            continue;
        }
        let ch = text[index..].chars().next().unwrap_or(' ');
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

fn push_span_preserving_newlines(out: &mut String, span: &str, keep_text: bool) {
    if keep_text {
        out.push_str(span);
        return;
    }
    for ch in span.chars() {
        out.push(if ch == '\n' { '\n' } else { ' ' });
    }
}

fn match_multiline_string_end(bytes: &[u8], start: usize, language: LanguageKind) -> Option<usize> {
    if let Some(end) = match_special_string_end(bytes, start, language) {
        return Some(end);
    }
    let delim = bytes[start];
    if !is_string_quote(delim, language) {
        return None;
    }
    if language == LanguageKind::PowerShell {
        return Some(scan_powershell_quoted_string_end(bytes, start, delim));
    }
    let allow_newline = string_allows_newline(delim, language);
    let allow_escape = string_allows_escape(bytes, start, delim, language);
    Some(scan_quoted_string_end(
        bytes,
        start,
        delim,
        allow_newline,
        allow_escape,
    ))
}

fn match_special_string_end(bytes: &[u8], start: usize, language: LanguageKind) -> Option<usize> {
    if let Some(end) = match_char_literal_end(bytes, start, language) {
        return Some(end);
    }
    match language {
        LanguageKind::Rust => match_rust_raw_string_end(bytes, start),
        LanguageKind::Python => match_python_triple_quote_end(bytes, start),
        LanguageKind::PowerShell => match_powershell_here_string_end(bytes, start),
        _ => None,
    }
}

fn utf8_char_len(first_byte: u8) -> usize {
    match first_byte {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1,
    }
}

fn match_escaped_char_literal_end(bytes: &[u8], start: usize) -> Option<usize> {
    let escaped = *bytes.get(start + 2)?;
    if matches!(escaped, b'\n' | b'\r') {
        return None;
    }
    let after_escape = start + 2 + utf8_char_len(escaped);
    let limit = bytes.len().min(start + 14);
    for (offset, &byte) in bytes.get(after_escape..limit)?.iter().enumerate() {
        if matches!(byte, b'\n' | b'\r') {
            return None;
        }
        if byte == b'\'' {
            return Some(after_escape + offset + 1);
        }
    }
    None
}

fn match_char_literal_end(bytes: &[u8], start: usize, language: LanguageKind) -> Option<usize> {
    if bytes[start] != b'\''
        || !matches!(
            language,
            LanguageKind::Rust | LanguageKind::Go | LanguageKind::CSharp
        )
    {
        return None;
    }
    let first = *bytes.get(start + 1)?;
    if first == b'\\' {
        return match_escaped_char_literal_end(bytes, start);
    }
    if matches!(first, b'\'' | b'\n' | b'\r') {
        return None;
    }
    let close = start + 1 + utf8_char_len(first);
    (bytes.get(close) == Some(&b'\'')).then_some(close + 1)
}

fn string_allows_escape(bytes: &[u8], start: usize, delim: u8, language: LanguageKind) -> bool {
    if language == LanguageKind::Batch || (language == LanguageKind::Go && delim == b'`') {
        return false;
    }
    if language == LanguageKind::Shell && delim == b'\'' {
        return start > 0 && bytes[start - 1] == b'$';
    }
    true
}

fn scan_powershell_quoted_string_end(bytes: &[u8], start: usize, delim: u8) -> usize {
    let mut pos = start + 1;
    while pos < bytes.len() {
        if delim == b'"' && bytes[pos] == b'`' {
            pos += escaped_step(bytes, pos);
            continue;
        }
        if bytes[pos] == delim {
            if bytes.get(pos + 1) == Some(&delim) {
                pos += 2;
                continue;
            }
            return pos + 1;
        }
        pos += 1;
    }
    bytes.len()
}

fn match_powershell_here_string_header(bytes: &[u8], start: usize) -> Option<(u8, usize)> {
    if bytes[start] != b'@' {
        return None;
    }
    let delim = *bytes.get(start + 1)?;
    if delim != b'"' && delim != b'\'' {
        return None;
    }
    let mut pos = start + 2;
    while pos < bytes.len() && matches!(bytes[pos], b' ' | b'\t' | b'\r') {
        pos += 1;
    }
    (bytes.get(pos) == Some(&b'\n')).then_some((delim, pos + 1))
}

fn match_powershell_here_string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let (delim, mut pos) = match_powershell_here_string_header(bytes, start)?;
    let needle = [delim, b'@'];
    while pos < bytes.len() {
        if bytes[pos..].starts_with(&needle) {
            return Some(pos + 2);
        }
        pos = find_newline_or_end(bytes, pos);
        if pos < bytes.len() {
            pos += 1;
        }
    }
    Some(bytes.len())
}

fn string_allows_newline(delim: u8, language: LanguageKind) -> bool {
    delim == b'`'
        || matches!(
            language,
            LanguageKind::Rust | LanguageKind::Php | LanguageKind::Shell | LanguageKind::Sql
        )
}

fn escaped_step(bytes: &[u8], pos: usize) -> usize {
    if pos + 1 < bytes.len() && bytes[pos + 1].is_ascii() {
        2
    } else {
        1
    }
}

fn scan_quoted_string_end(
    bytes: &[u8],
    start: usize,
    delim: u8,
    allow_newline: bool,
    allow_escape: bool,
) -> usize {
    let mut pos = start + 1;
    while pos < bytes.len() {
        if allow_escape && bytes[pos] == b'\\' {
            pos += escaped_step(bytes, pos);
            continue;
        }
        if bytes[pos] == delim {
            return pos + 1;
        }
        if !allow_newline && bytes[pos] == b'\n' {
            return pos;
        }
        pos += 1;
    }
    bytes.len()
}

fn match_python_triple_quote_end(bytes: &[u8], start: usize) -> Option<usize> {
    let rest = &bytes[start..];
    if !rest.starts_with(b"\"\"\"") && !rest.starts_with(b"'''") {
        return None;
    }
    let quote = bytes[start];
    let needle = [quote, quote, quote];
    let mut pos = start + 3;
    while pos < bytes.len() {
        if bytes[pos] == b'\\' {
            pos += escaped_step(bytes, pos);
            continue;
        }
        if bytes[pos..].starts_with(&needle) {
            return Some(pos + 3);
        }
        pos += 1;
    }
    Some(bytes.len())
}

fn match_block_comment_end(bytes: &[u8], start: usize, language: LanguageKind) -> Option<usize> {
    let rest = &bytes[start..];
    if (uses_slash_comments(language) || language == LanguageKind::Sql) && rest.starts_with(b"/*") {
        return Some(match_slash_star_comment_end(
            bytes,
            start + 2,
            language == LanguageKind::Rust,
        ));
    }
    if language == LanguageKind::Ts && rest.starts_with(b"<!--") {
        return Some(match_html_comment_end(bytes, start + 4));
    }
    if language == LanguageKind::PowerShell && rest.starts_with(b"<#") {
        return Some(match_powershell_block_comment_end(bytes, start + 2));
    }
    None
}

fn match_powershell_block_comment_end(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() {
        if bytes[pos..].starts_with(b"#>") {
            return pos + 2;
        }
        pos += 1;
    }
    bytes.len()
}

fn match_slash_star_comment_end(bytes: &[u8], mut pos: usize, nested: bool) -> usize {
    let mut depth = 1usize;
    while pos < bytes.len() {
        if nested && bytes[pos..].starts_with(b"/*") {
            depth += 1;
            pos += 2;
            continue;
        }
        if bytes[pos..].starts_with(b"*/") {
            depth -= 1;
            pos += 2;
            if depth == 0 {
                return pos;
            }
            continue;
        }
        pos += 1;
    }
    bytes.len()
}

fn match_html_comment_end(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() {
        if bytes[pos..].starts_with(b"-->") {
            return pos + 3;
        }
        pos += 1;
    }
    bytes.len()
}

fn is_line_comment_start(bytes: &[u8], index: usize, language: LanguageKind) -> bool {
    let rest = &bytes[index..];
    (uses_slash_comments(language) && rest.starts_with(b"//"))
        || is_hash_comment(rest, language)
        || (language == LanguageKind::Sql && rest.starts_with(b"--"))
        || (language == LanguageKind::Batch
            && batch_line_comment_marker_len(bytes, index).is_some())
}

fn find_newline_or_end(bytes: &[u8], start: usize) -> usize {
    let mut pos = start;
    while pos < bytes.len() && bytes[pos] != b'\n' {
        pos += 1;
    }
    pos
}

fn extract_comment_text(line: &str, language: LanguageKind) -> Option<&str> {
    let (_, body_start) = find_comment_start(line, language)?;
    let rest = &line[body_start..];
    let body = rest
        .strip_suffix("*/")
        .or_else(|| rest.strip_suffix("-->"))
        .or_else(|| rest.strip_suffix("#>"))
        .unwrap_or(rest);
    Some(body.trim())
}

fn find_comment_start(line: &str, language: LanguageKind) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if let Some(end) = match_string_literal_end(bytes, index, language) {
            index = end;
            continue;
        }
        if let Some(marker_len) = comment_marker_len(bytes, index, language) {
            return Some((index, index + marker_len));
        }
        index += 1;
    }
    None
}

fn scan_single_line_quoted_end(bytes: &[u8], start: usize, delim: u8, allow_escape: bool) -> usize {
    let escape = allow_escape.then_some(b'\\');
    codeint_model::scan::find_escaped_delimiter(bytes, start + 1, delim, escape)
        .map_or(bytes.len(), |end| end + 1)
}

fn match_string_literal_end(bytes: &[u8], start: usize, language: LanguageKind) -> Option<usize> {
    if let Some(end) = match_char_literal_end(bytes, start, language) {
        return Some(end);
    }
    if language == LanguageKind::Rust
        && let Some(end) = match_rust_raw_string_end(bytes, start)
    {
        return Some(end);
    }
    let delim = bytes[start];
    if !is_string_quote(delim, language) {
        return None;
    }
    if language == LanguageKind::PowerShell {
        return Some(scan_powershell_quoted_string_end(bytes, start, delim));
    }
    let allow_escape = string_allows_escape(bytes, start, delim, language);
    Some(scan_single_line_quoted_end(
        bytes,
        start,
        delim,
        allow_escape,
    ))
}

fn match_rust_raw_string_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes[start] != b'r' || (start > 0 && is_ident_byte(bytes[start - 1])) {
        return None;
    }
    let rest = &bytes[start + 1..];
    let hashes = rest.iter().take_while(|&&b| b == b'#').count();
    if rest.get(hashes) != Some(&b'"') {
        return None;
    }
    let body_start = start + 1 + hashes + 1;
    let close_offset = (body_start..bytes.len())
        .find(|&pos| bytes[pos] == b'"' && has_following_hashes(bytes, pos + 1, hashes));
    Some(close_offset.map_or(bytes.len(), |pos| pos + 1 + hashes))
}

fn has_following_hashes(bytes: &[u8], start: usize, count: usize) -> bool {
    start + count <= bytes.len() && bytes[start..start + count].iter().all(|&b| b == b'#')
}

fn is_string_quote(byte: u8, language: LanguageKind) -> bool {
    match byte {
        b'"' => language != LanguageKind::Sql,
        b'\'' => !matches!(
            language,
            LanguageKind::Rust | LanguageKind::Go | LanguageKind::CSharp | LanguageKind::Batch
        ),
        b'`' => matches!(
            language,
            LanguageKind::Ts | LanguageKind::Go | LanguageKind::Shell
        ),
        _ => false,
    }
}

fn comment_marker_len(bytes: &[u8], index: usize, language: LanguageKind) -> Option<usize> {
    let rest = &bytes[index..];
    if is_slash_comment(rest, language) {
        return Some(2);
    }
    if language == LanguageKind::PowerShell && rest.starts_with(b"<#") {
        return Some(2);
    }
    if is_hash_comment(rest, language) {
        return Some(1);
    }
    if language == LanguageKind::Sql && rest.starts_with(b"--") {
        return Some(2);
    }
    if language == LanguageKind::Ts && rest.starts_with(b"<!--") {
        return Some(4);
    }
    if language == LanguageKind::Batch {
        return batch_line_comment_marker_len(bytes, index);
    }
    None
}

fn batch_comment_candidate(rest: &[u8]) -> Option<(usize, bool)> {
    if rest.starts_with(b"::") {
        return Some((2, true));
    }
    let (prefix_len, after_at) = match rest.first().copied() {
        Some(b'@') => (4usize, &rest[1..]),
        Some(b'r' | b'R') => (3usize, rest),
        _ => return None,
    };
    if after_at.len() >= 3 && after_at[..3].eq_ignore_ascii_case(b"rem") {
        let next = after_at.get(3).copied();
        if matches!(
            next,
            None | Some(
                b' ' | b'\t' | b'\r' | b'\n' | b'&' | b'|' | b')' | b'^' | b',' | b';' | b'='
            )
        ) {
            return Some((prefix_len, false));
        }
    }
    None
}

fn batch_line_comment_marker_len(bytes: &[u8], index: usize) -> Option<usize> {
    let (marker_len, is_double_colon) = batch_comment_candidate(&bytes[index..])?;
    let prev_non_ws = bytes[..index]
        .iter()
        .rev()
        .find(|&&b| b != b' ' && b != b'\t')
        .copied();
    let valid_start = if is_double_colon {
        matches!(prev_non_ws, None | Some(b'\n' | b'\r'))
    } else {
        matches!(prev_non_ws, None | Some(b'\n' | b'\r' | b'&' | b'|' | b'('))
    };
    valid_start.then_some(marker_len)
}

fn is_slash_comment(rest: &[u8], language: LanguageKind) -> bool {
    uses_slash_comments(language) && (rest.starts_with(b"//") || rest.starts_with(b"/*"))
}

fn is_hash_comment(rest: &[u8], language: LanguageKind) -> bool {
    uses_hash_comments(language)
        && rest.starts_with(b"#")
        && !(language == LanguageKind::Php && rest.starts_with(b"#["))
}

fn uses_hash_comments(language: LanguageKind) -> bool {
    matches!(
        language,
        LanguageKind::Python | LanguageKind::Shell | LanguageKind::Php | LanguageKind::PowerShell
    )
}

fn uses_slash_comments(language: LanguageKind) -> bool {
    !matches!(
        language,
        LanguageKind::Python
            | LanguageKind::Shell
            | LanguageKind::Sql
            | LanguageKind::Batch
            | LanguageKind::PowerShell
    )
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

fn starts_with_any(haystack: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| haystack.starts_with(prefix))
}

fn contains_token(haystack: &str, needle: &str) -> bool {
    count_token_occurrences(haystack, needle) > 0
}

fn count_token_occurrences(haystack: &str, needle: &str) -> usize {
    let bytes = haystack.as_bytes();
    let needle_bytes = needle.as_bytes();
    if needle_bytes.is_empty() || needle_bytes.len() > bytes.len() {
        return 0;
    }
    let starts_ident = is_ident_byte(needle_bytes[0]);
    let mut count = 0usize;
    let mut offset = 0usize;
    while let Some(pos) = haystack[offset..].find(needle) {
        let absolute = offset + pos;
        let boundary_ok = !starts_ident
            || absolute == 0
            || !is_ident_byte(bytes[absolute - 1]) && bytes[absolute - 1] != b'.';
        if boundary_ok {
            count += 1;
        }
        offset = absolute + needle.len();
    }
    count
}

fn count_substring(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

fn contains_named_arg(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let mut offset = 0usize;
    while let Some(pos) = haystack[offset..].find(needle) {
        let absolute = offset + pos;
        let before_ok = absolute == 0 || !is_ident_byte(bytes[absolute - 1]);
        if before_ok {
            return true;
        }
        offset = absolute + needle.len();
    }
    false
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn plural<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 { singular } else { plural }
}

fn make_finding(
    rule: DiffCheckRule,
    path: &str,
    line: u32,
    kind: &str,
    detail: String,
) -> DiffCheckFinding {
    let hash = StableHasher::new()
        .write_bytes(b"diff-check")
        .write_bytes(&[0])
        .write_bytes(rule.key().as_bytes())
        .write_bytes(&[0])
        .write_bytes(path.as_bytes())
        .write_bytes(&[0])
        .write_bytes(kind.as_bytes())
        .write_bytes(&[0])
        .write_bytes(detail.as_bytes())
        .write_u64(u64::from(line))
        .finish();
    let id = format!("{hash:016x}");
    DiffCheckFinding {
        id,
        path: path.to_owned(),
        line: line.max(1),
        kind: kind.to_owned(),
        detail,
        owners: Vec::new(),
    }
}
