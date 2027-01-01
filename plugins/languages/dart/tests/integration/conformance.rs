use codeint_lang_dart::{Dart, flagged_line_rules};
use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::{LanguagePlugin, LowerError, Manifest, RepoPath, SourceSet, TokenKind};

fn lower(path: &str, src: &str) -> Result<codeint_model::FileModel, LowerError> {
    Dart.lower(&RepoPath::new(path).unwrap(), src, None)
}

#[test]
fn dart_contract_basics() {
    assert_eq!(Dart.extensions(), ["dart"]);
    assert!(
        Dart.reference_ranges()
            .unwrap()
            .for_metric("erosion")
            .is_some()
    );
    assert!(matches!(
        lower("a.rs", "fn f() {}"),
        Err(LowerError::UnsupportedFile { .. })
    ));
    assert!(matches!(
        lower("a.dart", "void f() {\n  var s = 'x;\n}\n"),
        Err(LowerError::Unparsable { message }) if message.contains("line 2")
    ));
    let empty = lower("a.dart", "").unwrap();
    assert_eq!(
        (empty.source_set, empty.source_lines),
        (SourceSet::Production, 0)
    );
}

#[test]
fn dart_functions_and_decisions() {
    let model = lower(
        "lib/eval.dart",
        "int eval(int? x) {\n\
           if (x != null && x > 0) {\n\
             for (var i = 0; i < x; i++) { x += i; }\n\
           }\n\
           final f = (int v) => v > 0 ? v : 0;\n\
           return switch (x ?? 0) { 0 => f(0), 1 => f(1), _ => 2 };\n\
         }\n",
    )
    .unwrap();
    assert_eq!(model.functions.len(), 2);
    let eval_fn = &model.functions[0];
    assert_eq!(
        (
            eval_fn.line,
            eval_fn.end_line,
            eval_fn.decision_points,
            eval_fn.source_lines,
            eval_fn.name.as_deref(),
            eval_fn.cognitive_complexity,
        ),
        (1, 7, 6, 7, Some("eval"), 5)
    );
    let arrow_fn = &model.functions[1];
    assert_eq!(
        (
            arrow_fn.line,
            arrow_fn.end_line,
            arrow_fn.decision_points,
            arrow_fn.source_lines,
            arrow_fn.name.as_deref(),
            arrow_fn.cognitive_complexity,
        ),
        (5, 5, 1, 1, None, 1)
    );
}

#[test]
fn dart_directives_and_resolution() {
    let model = lower(
        "lib/main.dart",
        "library a;\nimport 'dart:async';\nimport 'package:demo/u.dart';\npart 'h.dart';\npart of 'p.dart';\nint r() => 1;\n",
    )
    .unwrap();
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        ["dart:async", "h.dart", "package:demo/u.dart"]
    );
    assert!(
        model
            .tokens
            .iter()
            .filter(|t| t.line <= 5)
            .all(|t| t.kind == TokenKind::ImportOrExport)
    );

    let files = ["pubspec.yaml", "lib/main.dart", "lib/h.dart", "lib/u.dart"]
        .map(|p| RepoPath::new(p).unwrap());
    let reqs = [
        "package:demo/u.dart",
        "h.dart",
        "dart:async",
        "package:fl/m.dart",
        "x.dart",
    ]
    .into_iter()
    .map(|s| ImportRequest::new("lib/main.dart", s))
    .collect();
    let res = Dart
        .resolve_imports(
            &files,
            vec![Manifest {
                path: "pubspec.yaml".into(),
                text: "name: demo\n".into(),
            }],
            reqs,
            &[],
        )
        .expect("resolve imports");
    assert_eq!(res[0], Resolution::Resolved(vec!["lib/u.dart".into()]));
    assert_eq!(res[1], Resolution::Resolved(vec!["lib/h.dart".into()]));
    assert_eq!(res[2], Resolution::Builtin);
    assert_eq!(res[3], Resolution::External("fl".into()));
    assert!(matches!(res[4], Resolution::Unresolved(_)));
}

#[test]
fn dart_verbosity_rules() {
    let mut ids: Vec<_> = flagged_line_rules().collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            "catch-only-rethrows",
            "else-after-return",
            "if-else-returns-boolean",
            "ternary-yields-boolean",
            "trailing-bare-return"
        ]
    );
    let check = |rule: &str, bad: &str, good: &str| {
        assert!(
            lower("lib/a.dart", bad)
                .unwrap()
                .flagged_lines
                .iter()
                .any(|l| l.rule == rule)
        );
        assert!(
            !lower("lib/b.dart", good)
                .unwrap()
                .flagged_lines
                .iter()
                .any(|l| l.rule == rule)
        );
    };
    check(
        "else-after-return",
        "int f(int x){if(x>0){return 1;}else{return 2;}}",
        "int f(int x){var y=0;if(x>0){y=1;}else{y=2;}return y;}",
    );
    check(
        "if-else-returns-boolean",
        "bool f(int x){if(x>0){return true;}else{return false;}}",
        "int f(int x){if(x>0){return 1;}else{return 0;}}",
    );
    check(
        "catch-only-rethrows",
        "void f(){try{w();}catch(e){rethrow;}}",
        "void f(){try{w();}catch(e){log(e);rethrow;}}",
    );
    check(
        "ternary-yields-boolean",
        "bool f(int x)=>x>0?true:false;",
        "String f(int x)=>x>0?'a':'b';",
    );
    check(
        "trailing-bare-return",
        "void f(){w();return;}",
        "void f(bool x){if(x){return;}w();}",
    );
}

#[test]
fn dart_builtins_package_normalization_and_declared_dependencies() {
    const ROOT_PUBSPEC: &str = "\
name: acme_root
workspace:
  - packages/core
  - packages/app
dependencies:
  http: ^1.2.0
  intl:
dev_dependencies:
  lints: ^5.0.0
";
    const CORE_PUBSPEC: &str = "\
name: acme_core
dependencies:
  collection: ^1.19.0
";
    const APP_PUBSPEC: &str = "\
name: acme_app
dependencies:
  acme_core:
    path: ../core
  flutter:
    sdk: flutter
  path: ^1.9.0
dev_dependencies:
  flutter_test:
    sdk: flutter
  test: ^1.25.0
";
    const APP_MAIN: &str = "\
import 'dart:async';
import 'dart:convert';
import 'package:acme_core/core.dart';
import 'package:flutter/material.dart';
import 'package:path/path.dart';
import 'package:unlisted_pkg/widget.dart';

int run() => coreValue();
";
    let pubspecs = vec![
        Manifest {
            path: "pubspec.yaml".into(),
            text: ROOT_PUBSPEC.into(),
        },
        Manifest {
            path: "packages/core/pubspec.yaml".into(),
            text: CORE_PUBSPEC.into(),
        },
        Manifest {
            path: "packages/app/pubspec.yaml".into(),
            text: APP_PUBSPEC.into(),
        },
    ];
    let entry = "packages/app/lib/main.dart";
    let model = lower(entry, APP_MAIN).unwrap();
    let files = [
        "pubspec.yaml",
        "packages/core/pubspec.yaml",
        "packages/core/lib/core.dart",
        "packages/app/pubspec.yaml",
        entry,
    ]
    .map(|p| RepoPath::new(p).unwrap());
    let mut requests = Vec::new();
    for specifier in &model.runtime_imports {
        requests.push(ImportRequest::new(entry, specifier.specifier.clone()));
    }
    let resolutions = Dart
        .resolve_imports(&files, pubspecs.clone(), requests, &[])
        .expect("resolve imports");
    assert_eq!(
        resolutions,
        [
            Resolution::Builtin,
            Resolution::Builtin,
            Resolution::Resolved(vec!["packages/core/lib/core.dart".into()]),
            Resolution::External("flutter".into()),
            Resolution::External("path".into()),
            Resolution::External("unlisted_pkg".into()),
        ]
    );

    let deps = Dart
        .analyze_manifests(pubspecs)
        .unwrap()
        .declared_dependencies;
    let rendered: Vec<String> = deps
        .iter()
        .map(|d| format!("{}|{}|{:?}", d.package_root, d.name, d.kind))
        .collect();
    assert_eq!(
        rendered,
        [
            "|http|DepKind::Runtime",
            "|intl|DepKind::Runtime",
            "|lints|DepKind::Dev",
            "packages/app|flutter|DepKind::Runtime",
            "packages/app|path|DepKind::Runtime",
            "packages/app|flutter_test|DepKind::Dev",
            "packages/app|test|DepKind::Dev",
            "packages/core|collection|DepKind::Runtime",
        ]
    );
}

#[test]
fn dart_function_names_cover_functions_generics_methods_ctors_getters_and_closures() {
    let src = "\
T identity<T>(T value) => value;
class Counter {
  int _value;
  Counter(this._value);
  Counter.zero() : _value = 0;
  Counter.fromInt(int start) : _value = start {
    _value += 0;
  }
  int get current => _value;
  set current(int next) { _value = next; }
  bool operator ==(Object other) => identical(this, other);
  List<int> transform(List<int> items) {
    int localDouble(int n) => n * 2;
    return items.map((item) => localDouble(item)).where((item) {
      return item > 0;
    }).toList();
  }
}
";
    let model = lower("lib/names.dart", src).unwrap();
    let expected = [
        Some("identity"),
        Some("Counter.fromInt"),
        Some("current"),
        Some("current"),
        Some("operator =="),
        Some("transform"),
        Some("localDouble"),
        None,
        None,
    ];
    assert_eq!(model.functions.len(), expected.len());
    for (idx, want) in expected.into_iter().enumerate() {
        assert_eq!(model.functions[idx].name.as_deref(), want, "index {idx}");
    }
}

#[test]
fn dart_cognitive_complexity_distinguishes_flat_vs_nested_and_isolates_nested_functions() {
    let src = "\
int flatSwitch(int x) {
  switch (x) {
    case 1: return 10;
    case 2: return 20;
    case 3: return 30;
    case 4: return 40;
    default: return 0;
  }
}
int flatIfs(bool a, bool b, bool c, bool d) {
  var n = 0;
  if (a) { n += 1; }
  if (b) { n += 1; }
  if (c) { n += 1; }
  if (d) { n += 1; }
  return n;
}
int deeplyNested(bool a, bool b, bool c, bool d) {
  if (a) {
    if (b) {
      if (c) {
        if (d) { return 1; }
      }
    }
  }
  return 0;
}
int bareOnAndDoWhile(int n) {
  do {
    try {
      n -= 1;
    } on FormatException {
      return -1;
    }
  } while (n > 0);
  return n;
}
int complex(bool a, bool b, bool c, List<int> items) {
  if (a && b || c) {
    outer: for (final item in items) {
      if (item < 0) {
        break outer;
      } else if (item == 0) {
        continue outer;
      } else {
        try {
          final fn = (int v) {
            if (v > 0) {
              if (v > 1) { return v; }
            }
            return 0;
          };
          return fn(item);
        } on FormatException catch (e) {
          return complex(false, b, c, []);
        }
      }
    }
  }
  return 0;
}
";
    let model = lower("lib/cognitive.dart", src).unwrap();
    let expected: &[(Option<&str>, u32)] = &[
        (Some("flatSwitch"), 1),
        (Some("flatIfs"), 4),
        (Some("deeplyNested"), 10),
        (Some("bareOnAndDoWhile"), 3),
        (Some("complex"), 17),
        (None, 3),
    ];
    assert_eq!(model.functions.len(), expected.len());
    for (got, &(want_name, want_cog)) in model.functions.iter().zip(expected) {
        assert_eq!(got.name.as_deref(), want_name);
        assert_eq!(got.cognitive_complexity, want_cog, "for {want_name:?}");
    }
}

#[test]
fn dart_switch_case_nullable_type_patterns_are_not_counted_as_ternaries() {
    let src = "\
int classify(Object? value) {
  switch (value) {
    case int? _: return 1;
    case double? _: return 2;
    case String? _: return 3;
    case bool? _: return 4;
    case List? _: return 5;
    case Map? _: return 6;
    case Set? _: return 7;
    case num? _: return 8;
    default: return 0;
  }
}
int guarded(Object? value, bool flag) {
  switch (value) {
    case int? x when flag ? x != null : false:
      return 1;
    case String? _:
    default:
      return 0;
  }
}
";
    let model = lower("lib/patterns.dart", src).unwrap();
    assert_eq!(model.functions.len(), 2);

    let classify = &model.functions[0];
    assert_eq!(classify.name.as_deref(), Some("classify"));
    assert_eq!(classify.cognitive_complexity, 1);
    assert_eq!(classify.decision_points + 1, 9);

    let guarded = &model.functions[1];
    assert_eq!(guarded.name.as_deref(), Some("guarded"));
    assert_eq!(guarded.cognitive_complexity, 3);
    assert_eq!(guarded.decision_points + 1, 4);
}

#[test]
fn dart_switch_expression_nullable_patterns_before_ternary_are_not_counted_as_ternaries() {
    let src = "\
int evaluate(Object? v, bool c) {
  return switch (v) {
    int? n => c ? 1 : 2,
    double? n => c ? 3 : 4,
    String? n => c ? 5 : 6,
    bool? n => c ? 7 : 8,
    List? n => c ? 9 : 10,
    Map? n => c ? 11 : 12,
    Set? n => c ? 13 : 14,
    num? n => c ? 15 : 16,
    _ => 0,
  };
}
";
    let model = lower("lib/switch_expr.dart", src).unwrap();
    assert_eq!(model.functions.len(), 1);
    let evaluate = &model.functions[0];
    assert_eq!(evaluate.name.as_deref(), Some("evaluate"));
    assert_eq!(evaluate.decision_points, 16);
    assert_eq!(evaluate.decision_points + 1, 17);
    assert_eq!(evaluate.cognitive_complexity, 17);
}

#[test]
fn dart_nullable_declarations_when_guards_and_nested_ternaries_count_accurately() {
    let src = "\
int assignNullable(bool c) {
  int? a = c ? 1 : 2;
  int? b = c ? 3 : 4;
  int? d = c ? 5 : 6;
  int? e = c ? 7 : 8;
  int? f = c ? 9 : 10;
  int? g = c ? 11 : 12;
  int? h = c ? 13 : 14;
  int? i = c ? 15 : 16;
  return a ?? b ?? d ?? e ?? f ?? g ?? h ?? i ?? 0;
}
int guardedSwitchExpr(Object? v, bool c) {
  return switch (v) {
    int? n when c ? n != null : false => 1,
    double? n when c ? n != null : false => 2,
    String? n when c ? n != null : false => 3,
    bool? n when c ? n != null : false => 4,
    List? n when c ? n != null : false => 5,
    Map? n when c ? n != null : false => 6,
    Set? n when c ? n != null : false => 7,
    num? n when c ? n != null : false => 8,
    _ => 0,
  };
}
int nestedParenthesized(bool a, bool b) {
  final x = a ? (b ? 1 : 2) : 3;
  return x;
}
int nestedUnparenthesized(bool a, bool b) {
  final y = a ? b ? 1 : 2 : 3;
  return y;
}
";
    let model = lower("lib/ternary_edges.dart", src).unwrap();
    let got: Vec<(Option<&str>, u32, u32)> = model
        .functions
        .iter()
        .map(|f| {
            (
                f.name.as_deref(),
                f.decision_points + 1,
                f.cognitive_complexity,
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (Some("assignNullable"), 17, 8),
            (Some("guardedSwitchExpr"), 17, 17),
            (Some("nestedParenthesized"), 3, 3),
            (Some("nestedUnparenthesized"), 3, 3),
        ]
    );
}

#[test]
fn dart_deep_ternaries_and_null_aware_index_chains_avoid_exponential_scan() {
    let nested_conds: String = (0..30).map(|i| format!("c{i} ? ")).collect();
    let nested_alts: String = (1..=30).map(|i| format!(" : {i}")).collect();
    let null_indexes: String = (0..30).map(|i| format!("?[{i}]")).collect();
    let src = format!(
        "int deeplyNestedTernary(bool c0) {{\n  return {nested_conds}0{nested_alts};\n}}\n\
         dynamic chainedNullAwareIndex(dynamic a) {{\n  return a{null_indexes};\n}}\n"
    );
    let model = lower("lib/deep_ternary_perf.dart", &src).unwrap();
    assert_eq!(model.functions.len(), 2);

    let nested = &model.functions[0];
    assert_eq!(nested.name.as_deref(), Some("deeplyNestedTernary"));
    assert_eq!(nested.decision_points + 1, 31);
    assert_eq!(nested.cognitive_complexity, 465);

    let chained = &model.functions[1];
    assert_eq!(chained.name.as_deref(), Some("chainedNullAwareIndex"));
    assert_eq!(chained.decision_points, 0);
    assert_eq!(chained.cognitive_complexity, 0);
}

#[test]
fn dart_conditional_imports_and_exports_extract_all_target_uris() {
    let src = "\
import 'adapters/io_adapter.dart'
    if (dart.library.js_interop) 'adapters/browser_adapter.dart'
    if (dart.library.html) 'adapters/browser_adapter.dart'
    as adapter;
import 'compute_io.dart' if (dart.library.html == 'true') 'compute_web.dart';
export 'stub.dart'
    if (dart.library.io) 'dio_for_native.dart'
    if (dart.library.html) 'dio_for_browser.dart';
int ready() => 1;
";
    let model = lower("lib/src/adapter.dart", src).unwrap();
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        [
            "adapters/browser_adapter.dart",
            "adapters/io_adapter.dart",
            "compute_io.dart",
            "compute_web.dart",
            "dio_for_browser.dart",
            "dio_for_native.dart",
            "stub.dart",
        ]
    );
    assert!(
        model
            .tokens
            .iter()
            .filter(|t| t.line <= 8)
            .all(|t| t.kind == TokenKind::ImportOrExport)
    );
}

fn assert_fn_decisions(path: &str, src: &str, expected: &[(Option<&str>, u32)]) {
    let model = lower(path, src).unwrap();
    let got: Vec<(Option<&str>, u32)> = model
        .functions
        .iter()
        .map(|f| (f.name.as_deref(), f.decision_points))
        .collect();
    assert_eq!(got, expected);
}

#[test]
fn dart_string_interpolation_comments_and_nested_strings_parse_cleanly() {
    let src = "\
String render(List<int> items) {
  final summary = '''
    ${switch (items) {
      [] => 'none',
      // don't break on apostrophe or { inside line comment
      [_] => r'single ($items)',
      /* nested /* block ' comment with { */ */
      [_, ...] => 'many',
    }}
  ''';
  return summary;
}
";
    let model = lower("lib/templates.dart", src).unwrap();
    assert_eq!(model.functions.len(), 1);
    assert_eq!(
        (
            model.functions[0].name.as_deref(),
            model.functions[0].line,
            model.functions[0].end_line,
        ),
        (Some("render"), 1, 12)
    );
}

#[test]
fn dart_switch_expression_patterns_are_not_functions_while_arm_closures_are() {
    let src = "\
sealed class LoadState {}
final class Loading extends LoadState {}
final class Loaded extends LoadState {
  final List<int> items;
  Loaded(this.items);
}
int Function(int) describe(LoadState state, (int, int) pair) {
  final label = switch (state) {
    Loading() => 0,
    Loaded(:final items) => switch (items.length) {
      0 => 1,
      1 => 2,
      _ => 3,
    },
  };
  final sum = switch (pair) {
    (int a, int b) => a + b,
  };
  return switch (label + sum) {
    0 => (int x) => x + 1,
    _ => (int x) => x * 2,
  };
}
";
    assert_fn_decisions(
        "lib/switch_patterns.dart",
        src,
        &[(Some("describe"), 4), (None, 0), (None, 0)],
    );
}

#[test]
fn dart_closures_after_return_arrow_and_yield_are_extracted_and_isolated() {
    let src = "\
int Function(int) makeAdder(int base) {
  return (int x) {
    if (x > 0 && base > 0) {
      return x + base;
    }
    return base;
  };
}
int Function(int) makeCurried(int k) => (int v) => v > k ? v : k;
Iterable<int Function(int)> makeSeq() sync* {
  yield (int v) => v == 0 ? 1 : v;
}
";
    assert_fn_decisions(
        "lib/closures.dart",
        src,
        &[
            (Some("makeAdder"), 0),
            (None, 2),
            (Some("makeCurried"), 0),
            (None, 1),
            (Some("makeSeq"), 0),
            (None, 1),
        ],
    );
}

#[test]
fn dart_constructor_initializers_with_braces_switch_and_calls_parse_accurately() {
    let src = "\
class CacheBox {
  final Map<String, Object> entries;
  final int mode;
  CacheBox() : entries = <String, Object>{}, mode = 0;
  CacheBox.fromMap(Map<String, Object>? raw) : entries = raw ?? {}, mode = 1;
  CacheBox.resolved(Object input, bool strict)
      : entries = <String, Object>{},
        mode = switch (input) {
          int n => n,
          _ => 0,
        } {
    if (strict && mode < 0) {
      entries['err'] = mode;
    }
  }
  CacheBox.wrapped(int seed) : entries = buildEntries(seed), mode = seed {
    if (seed > 0) {
      entries['ok'] = seed;
    }
  }
}
int matchState(Object? value, bool flag) {
  final fallback = flag ? makeDefault(1) : 0;
  switch (value) {
    case CacheBox(:final mode):
      return mode + fallback;
    default:
      return fallback;
  }
}
";
    assert_fn_decisions(
        "lib/ctors.dart",
        src,
        &[
            (Some("CacheBox.resolved"), 2),
            (Some("CacheBox.wrapped"), 1),
            (Some("matchState"), 2),
        ],
    );
}

#[test]
fn dart_arrow_generics_multiline_strings_extension_types_and_decisions() {
    let src = "\
final part = 'literal';
extension type const UserId._(int raw) {
  int get extension => raw;
  String get operator => '''
line one
line two
line three
''';
}
Map<String, dynamic> toPayload(int a, int b) => <String, dynamic>{
  'first': a,
  'second': b,
};
int countDown(Object? input, bool flag) {
  var total = 1..toString();
  if (input case final int n when flag ? n > 0 : false) {
    var left = n;
    do {
      left -= 1;
    } while (left > 0);
    return left + total;
  }
  return total;
}
";
    let model = lower("lib/dart3_edges.dart", src).unwrap();
    assert!(model.runtime_imports.is_empty());
    assert!(
        model
            .tokens
            .iter()
            .all(|t| t.kind != TokenKind::ImportOrExport)
    );
    let got: Vec<(Option<&str>, u32, u32, u32)> = model
        .functions
        .iter()
        .map(|f| (f.name.as_deref(), f.line, f.end_line, f.decision_points))
        .collect();
    assert_eq!(
        got,
        [
            (Some("extension"), 3, 3, 0),
            (Some("operator"), 4, 8, 0),
            (Some("toPayload"), 10, 13, 0),
            (Some("countDown"), 14, 24, 3),
        ]
    );
}

#[test]
fn dart_planted_defects_all_five_verbosity_rules_achieve_full_recall() {
    let planted = "\
sealed class Event {}
final class Ping extends Event {}
extension type const TokenId(int raw) {}
int checkElseAfterReturn(int x) {
  if (x > 0) {
    return 1;
  } else {
    return 2;
  }
}
bool checkIfElseBool(int x) {
  if (x > 0) {
    return true;
  } else {
    return false;
  }
}
void checkCatchRethrow(void Function() work) {
  try {
    work();
  } catch (err) {
    rethrow;
  }
}
bool checkTernaryBool(int x) => x > 0 ? true : false;
void checkTrailingReturn(Event event) {
  final tag = '''${switch (event) {
    // don't trip lexer on comment
    Ping() => 'ping',
  }}''';
  if (tag.isNotEmpty) {
    tag.length;
  }
  return;
}
";
    let model = lower("lib/planted.dart", planted).unwrap();
    let mut seen: Vec<&str> = model
        .flagged_lines
        .iter()
        .map(|fl| fl.rule.as_str())
        .collect();
    seen.sort_unstable();
    seen.dedup();
    let mut expected: Vec<&str> = flagged_line_rules().collect();
    expected.sort_unstable();
    assert_eq!(seen, expected);

    let clean = "\
sealed class Result {}
final class Ok extends Result { final int v; Ok(this.v); }
final class Err extends Result {}
int evaluate(Result r, bool flag) {
  return switch (r) {
    Ok(:final v) when flag ? v > 0 : false => v,
    Ok() => 0,
    Err() => -1,
  };
}
";
    let clean_model = lower("lib/clean.dart", clean).unwrap();
    assert!(clean_model.flagged_lines.is_empty());
}

#[test]
fn dart_parser_accuracy_regressions_rc1_through_rc8() {
    type DecisionCase<'a> = (&'a str, &'a str, &'a [(Option<&'a str>, u32)]);
    let cases: &[DecisionCase<'_>] = &[
        (
            "lib/interp_decisions.dart",
            "\
String formatSummary(bool ok, int? count, List<int> items) {
  final header = 'status: ${ok && count != null ? count : 0} (${count ?? -1})';
  final nested = 'items: ${items.map((x) => x > 0 ? '$x' : '0').join(', ')}';
  final simple = 'plain $ok $count';
  return '$header $nested $simple';
}
class InterpolatedInit {
  final String label;
  InterpolatedInit(int? n) : label = 'v=${n ?? 0}' {
    if (label.isNotEmpty) {
      label.length;
    }
  }
}
",
            &[
                (Some("formatSummary"), 3),
                (None, 1),
                (Some("InterpolatedInit"), 1),
            ],
        ),
        (
            "lib/primary_ctors.dart",
            "\
class Rank._(int value) {
  int doubled() => value * 2;
}
abstract class Pile() {
  bool get isEmpty => true;
}
enum FlowerPaint() {
  red,
  blue;
  String label() => name;
}
class CollisionDetection<T extends Object>({required T seed}) {
  T current() => seed;
}
",
            &[
                (Some("doubled"), 0),
                (Some("isEmpty"), 0),
                (Some("label"), 0),
                (Some("current"), 0),
            ],
        ),
        (
            "lib/logical_patterns.dart",
            "\
int classifySwitch(int x, bool a, bool b) {
  switch (x) {
    case 1 || 2 || 3:
      return 1;
    case >= 4 && <= 10 when a && b:
      return 2;
    default:
      return 0;
  }
}
int classifyExpr(int x, bool a, bool b) {
  return switch (x) {
    1 || 2 => 10,
    >= 3 && <= 9 when a || b => 20,
    _ => 0,
  };
}
int classifyIfCase(int x, bool a, bool b) {
  if (x case 1 || 2 when a && b) {
    return 1;
  }
  if (x case (3 || 4)) {
    return 2;
  }
  return 0;
}
",
            &[
                (Some("classifySwitch"), 3),
                (Some("classifyExpr"), 3),
                (Some("classifyIfCase"), 3),
            ],
        ),
        (
            "lib/new_ctors.dart",
            "\
class Node {
  final int value;
  new(int v) : value = v {
    if (value > 0) {
      value.toString();
    }
  }
  new condition(int v, bool flag) : value = flag ? v : 0 {
    if (value < 0) {
      value.abs();
    }
  }
}
",
            &[(Some("new"), 1), (Some("condition"), 1)],
        ),
        (
            "lib/primary_ctor_body.dart",
            "\
class Component() {
  final Object transform;
  final Object color;
  this
      : transform = Transform2D(),
        color = Color(0xFF000000) {
    final helper = (int x) => x > 0 ? x : 0;
    helper(1);
  }
  int render() => 1;
}
",
            &[(None, 1), (Some("render"), 0)],
        ),
        (
            "lib/ternary_generics_assign.dart",
            "\
Map<String, dynamic> buildMap(bool flag, Map<String, int> target, String k, int v) {
  flag ? target[k] = v : target[k] = 0;
  return flag ? <String, dynamic>{k: v} : <String, dynamic>{};
}
",
            &[(Some("buildMap"), 2)],
        ),
        (
            "lib/null_aware_elements.dart",
            "\
Map<String, Object> buildConfig(String? key, Object? val, bool flag, String? extra) {
  return {
    ?key: val ?? 'default',
    'fixed': ?val,
    if (flag) ?extra: 1 else ?key: 2,
    for (final k in <String?>[key, extra]) ?k: 3,
  };
}
",
            &[(Some("buildConfig"), 3)],
        ),
    ];
    for &(path, src, expected) in cases {
        assert_fn_decisions(path, src, expected);
    }

    let ternary_arrow_src = "\
int Function(int) pickHandler(bool fast, bool clamp) {
  final fn = fast
      ? (int x) => clamp ? (x > 0 ? x : 0) : x
      : (int x) => x + 1;
  return fn;
}
Map<String, int> Function(int) pickMap(bool flag) {
  return flag ? (int x) => {'a': x} : (int x) => {'b': x};
}
";
    let model = lower("lib/ternary_arrow.dart", ternary_arrow_src).unwrap();
    let expected_spans: &[(Option<&str>, u32, u32, u32)] = &[
        (Some("pickHandler"), 1, 6, 1),
        (None, 3, 3, 2),
        (None, 4, 4, 0),
        (Some("pickMap"), 7, 9, 1),
        (None, 8, 8, 0),
        (None, 8, 8, 0),
    ];
    assert_eq!(model.functions.len(), expected_spans.len());
    for (func, &(name, line, end_line, decisions)) in model.functions.iter().zip(expected_spans) {
        assert_eq!(
            (
                func.name.as_deref(),
                func.line,
                func.end_line,
                func.decision_points
            ),
            (name, line, end_line, decisions)
        );
    }
}

#[test]
fn nullable_type_question_and_when_identifier_precision() {
    type ExpectedMetrics<'a> = (Option<&'a str>, u32, u32);
    let cases: &[(&str, &str, &[ExpectedMetrics<'_>])] = &[
        (
            "lib/ternary_nullable_generics.dart",
            "\
int callGeneric(bool flag) => flag ? foo<int?>() : 0;
int listLiteral(bool flag) => flag ? <int?>[1].length : 0;
int mapLiteral(bool flag) => flag ? <String, int?>{'a': 1}.length : 0;
bool isGeneric(bool flag, Object? x) => flag ? x is List<int?> : false;
List<int?>? asGeneric(bool flag, Object? x) => flag ? x as List<int?> : null;
int nestedGeneric(bool flag) => flag ? foo<List<int?>>() : 0;
int fnTypeGeneric(bool flag) => flag ? foo<int? Function()>() : 0;
",
            &[
                (Some("callGeneric"), 1, 1),
                (Some("listLiteral"), 1, 1),
                (Some("mapLiteral"), 1, 1),
                (Some("isGeneric"), 1, 1),
                (Some("asGeneric"), 1, 1),
                (Some("nestedGeneric"), 1, 1),
                (Some("fnTypeGeneric"), 1, 1),
            ],
        ),
        (
            "lib/switch_expr_member_when.dart",
            "\
enum Mode { when, now }
int classify(Mode m) => switch (m) {
  Mode.when || Mode.now => 1,
  _ => 0,
};
",
            &[(Some("classify"), 1, 1)],
        ),
        (
            "lib/ternary_when_ident.dart",
            "int pickWhen(int when, bool flag) => flag ? when : 0;\n",
            &[(Some("pickWhen"), 1, 1)],
        ),
        (
            "lib/ternary_nullable_fn_types.dart",
            "\
bool isListFn(bool outer, Object x) => outer ? x is List<int?>? Function() : false;
Type pickFnType(int a, int b) => a < b ? Function : Object;
",
            &[(Some("isListFn"), 1, 1), (Some("pickFnType"), 1, 1)],
        ),
        (
            "lib/switch_expr_rel_guard.dart",
            "int relGuard(int x, int limit, int b, int c, bool d) => switch (x) { < limit when b > (c) && d => 1, _ => 0 };\n",
            &[(Some("relGuard"), 2, 2)],
        ),
    ];
    for &(path, src, expected) in cases {
        let model = lower(path, src).unwrap();
        let actual: Vec<(Option<&str>, u32, u32)> = model
            .functions
            .iter()
            .map(|f| (f.name.as_deref(), f.decision_points, f.cognitive_complexity))
            .collect();
        assert_eq!(actual, expected, "mismatch in {path}");
    }

    type ExpectedSpanMetrics<'a> = (Option<&'a str>, u32, u32, u32);
    let span_cases: &[(&str, &str, &[ExpectedSpanMetrics<'_>])] = &[
        (
            "lib/nullable_is_in_ternary_arrow.dart",
            "\
bool Function(Object?, bool) pick(bool outer) {
  return outer ? (Object? x, bool y) => x is int? && y : (Object? x, bool y) => false;
}
",
            &[(Some("pick"), 1, 3, 1), (None, 2, 2, 1), (None, 2, 2, 0)],
        ),
        (
            "lib/nullable_is_fn_in_ternary_arrow.dart",
            "\
bool Function(bool) pickIsFn(bool outer, Object x) => outer ? (bool a) => x is int? Function() : (bool a) => false;
bool Function(bool) pickIsListFn(bool outer, Object x) => outer ? (bool a) => x is List<int?>? Function() : (bool a) => false;
bool Function(bool) pickIsGenericFn(bool outer, Object x) => outer ? (bool a) => x is int? Function<T>(T) : (bool a) => false;
",
            &[
                (Some("pickIsFn"), 1, 1, 1),
                (None, 1, 1, 0),
                (None, 1, 1, 0),
                (Some("pickIsListFn"), 2, 2, 1),
                (None, 2, 2, 0),
                (None, 2, 2, 0),
                (Some("pickIsGenericFn"), 3, 3, 1),
                (None, 3, 3, 0),
                (None, 3, 3, 0),
            ],
        ),
    ];
    for &(path, src, expected) in span_cases {
        let model = lower(path, src).unwrap();
        let actual: Vec<ExpectedSpanMetrics<'_>> = model
            .functions
            .iter()
            .map(|f| (f.name.as_deref(), f.line, f.end_line, f.decision_points))
            .collect();
        assert_eq!(actual, expected, "mismatch in {path}");
    }
}

#[test]
fn dart_triple_quoted_adjacent_and_escaped_quotes_match_language_spec() {
    let valid = "\
String samples() {
  final adjacent = \"\"\"hello\"\"\"\"world\";
  final fiveQuotes = \"\"\"a\"\"\"\"\";
  final escapedEnd = \"\"\"a\\\"\"\"\";
  final rawSlash = r\"\"\"a\\\"\"\";
  return adjacent + fiveQuotes + escapedEnd + rawSlash;
}
";
    let model = lower("lib/triple_quotes.dart", valid).expect("valid Dart triple quotes lower");
    assert_eq!(model.functions.len(), 1);
    assert_eq!(model.functions[0].name.as_deref(), Some("samples"));

    let invalid = "final broken = \"\"\"say \"hi\"\"\"\";\n";
    assert!(matches!(
        lower("lib/invalid_triple.dart", invalid),
        Err(LowerError::Unparsable { .. })
    ));
}
