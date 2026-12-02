import ast
import io
import json
import os
import sys
import tokenize
from itertools import dropwhile, takewhile

NON_ASCII_TO_PLACEHOLDER = bytes(range(128)) + b"?" * 128

FUNCTION_NODES = (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)
SINGLE_DECISIONS = (
    ast.If,
    ast.IfExp,
    ast.For,
    ast.AsyncFor,
    ast.While,
    ast.ExceptHandler,
)


def is_bare_wildcard(case):
    pattern = case.pattern
    plain = isinstance(pattern, ast.MatchAs) and pattern.pattern is None
    return plain and pattern.name is None and case.guard is None


def case_weight(case):
    if is_bare_wildcard(case):
        return 0
    return 1 + int(case.guard is not None)


def decision_weight(node):
    if isinstance(node, SINGLE_DECISIONS):
        return 1
    if isinstance(node, ast.comprehension):
        return 1 + len(node.ifs)
    if isinstance(node, ast.BoolOp):
        return len(node.values) - 1
    if isinstance(node, ast.match_case):
        return case_weight(node)
    return 0


def own_decisions(function):
    total = 0
    pending = list(ast.iter_child_nodes(function))
    while pending:
        node = pending.pop()
        if isinstance(node, FUNCTION_NODES):
            continue
        total += decision_weight(node)
        pending.extend(ast.iter_child_nodes(node))
    return total


def functions(tree):
    return [
        [node.lineno, node.end_lineno, own_decisions(node)]
        for node in ast.walk(tree)
        if isinstance(node, FUNCTION_NODES)
    ]


def is_type_checking_guard(node):
    test = node.test
    named = isinstance(test, ast.Name) and test.id == "TYPE_CHECKING"
    attribute = isinstance(test, ast.Attribute) and test.attr == "TYPE_CHECKING"
    return named or attribute


def import_source_lines(source):
    physical_lines = source.replace(b"\r\n", b"\n").replace(b"\r", b"\n")
    lines = io.BytesIO(physical_lines)
    first = lines.readline()
    bom = b"\xef\xbb\xbf" if first.startswith(b"\xef\xbb\xbf") else b""
    header = first[len(bom):] + lines.readline()
    encoding_header = bom + header.translate(NON_ASCII_TO_PLACEHOLDER)
    encoding, _ = tokenize.detect_encoding(io.BytesIO(encoding_header).readline)
    decoded = source.decode(encoding)
    if decoded.isascii():
        return None
    return decoded.encode().splitlines()


def source_spelling(node, lines, *, stop, after=None):
    if lines is None:
        return None
    segment = lines[node.lineno - 1 : node.end_lineno]
    segment[-1] = segment[-1][:node.end_col_offset]
    segment[0] = segment[0][node.col_offset:]
    source = b"\n".join(segment)
    if source.isascii():
        return None
    tokens = tokenize.generate_tokens(io.StringIO(source.decode()).readline)
    parts = (
        token.string
        for token in tokens
        if token.type in (tokenize.NAME, tokenize.OP)
        or (token.type == tokenize.ERRORTOKEN and not token.string.isspace())
    )
    if after is not None:
        parts = dropwhile(lambda part: part != after, parts)
        next(parts, None)
    return "".join(takewhile(lambda part: part != stop, parts))


def imported_name(alias, lines):
    return source_spelling(alias, lines, stop="as") or alias.name


def record_from_import(node, lines, found, grouped):
    dots = "." * node.level
    if node.module is None:
        found.update(
            dots if alias.name == "*" else dots + imported_name(alias, lines)
            for alias in node.names
        )
        return
    module = source_spelling(node, lines, stop="import", after="from") or dots + node.module
    if module == "__future__":
        return
    if node.names[0].name == "*":
        found.add(module)
    else:
        grouped.setdefault(module, set()).update(imported_name(alias, lines) for alias in node.names)


def imports(tree, lines):
    found = set()
    grouped = {}
    pending = [tree]
    while pending:
        node = pending.pop()
        if isinstance(node, ast.If) and is_type_checking_guard(node):
            pending.extend(node.orelse)
            continue
        if isinstance(node, ast.Import):
            found.update(imported_name(alias, lines) for alias in node.names)
        elif isinstance(node, ast.ImportFrom):
            record_from_import(node, lines, found, grouped)
        pending.extend(ast.iter_child_nodes(node))
    found.difference_update(grouped)
    found.update(
        f"from {module} import {','.join(sorted(names))}" for module, names in grouped.items()
    )
    return sorted(found)


def describe(path):
    try:
        with open(path, "rb") as handle:
            source = handle.read()
        tree = ast.parse(source, filename=path)
        import_specifiers = imports(tree, import_source_lines(source))
    except (SyntaxError, ValueError, tokenize.TokenError) as error:
        return {"path": path, "error": str(error)}
    return {"path": path, "functions": functions(tree), "imports": import_specifiers}


def main():
    with open(sys.argv[1], "rb") as listing:
        paths = [os.fsdecode(path) for path in listing.read().split(b"\0") if path]
    for path in paths:
        print(json.dumps(describe(path)))


main()
