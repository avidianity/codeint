using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Serialization;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;

var jsonOptions = new JsonSerializerOptions
{
    DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
    Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
};

var utf8Strict = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);
var parseOptions = CSharpParseOptions.Default
    .WithLanguageVersion(LanguageVersion.Preview)
    .WithFeatures([new KeyValuePair<string, string>("FileBasedProgram", "true")]);

var listingBytes = File.ReadAllBytes(args[0]);
var listingText = utf8Strict.GetString(listingBytes);
foreach (var path in listingText.Split('\0', StringSplitOptions.RemoveEmptyEntries))
{
    var report = Describe(path, utf8Strict, parseOptions);
    Console.WriteLine(JsonSerializer.Serialize(report, jsonOptions));
}

static OracleReport Describe(string path, Encoding utf8Strict, CSharpParseOptions parseOptions)
{
    string content;
    try
    {
        var bytes = File.ReadAllBytes(path);
        var offset = bytes.Length >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF ? 3 : 0;
        content = utf8Strict.GetString(bytes, offset, bytes.Length - offset);
    }
    catch (Exception error) when (error is IOException or UnauthorizedAccessException or DecoderFallbackException)
    {
        return new OracleReport(path, null, null, error.Message);
    }

    var tree = ParseActiveBranches(content, parseOptions, path);
    var firstError = tree
        .GetDiagnostics()
        .FirstOrDefault(diagnostic => diagnostic.Severity == DiagnosticSeverity.Error && diagnostic.Id != "CS1029");
    if (firstError is not null)
    {
        return new OracleReport(path, null, null, firstError.GetMessage());
    }

    var root = tree.GetCompilationUnitRoot();
    var collector = new FunctionCollector(tree);
    collector.Collect(root);
    var imports = CollectImports(root);
    return new OracleReport(path, collector.Functions, imports, null);
}

static SyntaxTree ParseActiveBranches(string content, CSharpParseOptions parseOptions, string path)
{
    var initial = CSharpSyntaxTree.ParseText(content, parseOptions, path);
    var edits = CollectDirectiveEdits(initial);
    if (edits.Count == 0)
    {
        return initial;
    }

    return CSharpSyntaxTree.ParseText(ApplyDirectiveEdits(content, edits), parseOptions, path);
}

static List<DirectiveEdit> CollectDirectiveEdits(SyntaxTree tree)

{
    var directives = tree.GetRoot()
        .DescendantTrivia(descendIntoTrivia: true)
        .Where(trivia => trivia.HasStructure)
        .Select(trivia => trivia.GetStructure())
        .OfType<DirectiveTriviaSyntax>()
        .ToList();
    var symbolDirectives = CollectSymbolDirectives(directives);
    var edits = new List<DirectiveEdit>();
    foreach (var directive in directives)
    {
        if (TryBuildDirectiveEdit(directive, symbolDirectives) is { } edit)
        {
            edits.Add(edit);
        }
    }

    return edits;
}


static List<SymbolDirective> CollectSymbolDirectives(List<DirectiveTriviaSyntax> directives)

{
    var symbolDirectives = new List<SymbolDirective>();
    var depth = 0;
    foreach (var directive in directives)
    {
        switch (directive)
        {
            case IfDirectiveTriviaSyntax:
                depth++;
                break;
            case EndIfDirectiveTriviaSyntax:
                depth = Math.Max(0, depth - 1);
                break;
            case DefineDirectiveTriviaSyntax define:
                symbolDirectives.Add(new SymbolDirective(define.SpanStart, define.Name.ValueText, "#define", depth > 0));
                break;
            case UndefDirectiveTriviaSyntax undef:
                symbolDirectives.Add(new SymbolDirective(undef.SpanStart, undef.Name.ValueText, "#undef", depth > 0));
                break;
        }
    }

    return symbolDirectives;
}


static DirectiveEdit? TryBuildDirectiveEdit(DirectiveTriviaSyntax directive, List<SymbolDirective> symbolDirectives)

{
    ExpressionSyntax? condition = directive switch
    {
        IfDirectiveTriviaSyntax ifDirective => ifDirective.Condition,
        ElifDirectiveTriviaSyntax elifDirective => elifDirective.Condition,
        _ => null,
    };
    if (condition is null || condition.IsMissing)
    {
        return null;
    }

    var normalized = new string(condition.ToString().Where(character => !char.IsWhiteSpace(character)).ToArray());
    if (normalized == "0")
    {
        return new DirectiveEdit(condition.Span.Start, condition.Span.Length, "false");
    }

    if (condition.ContainsDiagnostics)
    {
        return new DirectiveEdit(condition.Span.Start, condition.Span.Length, "true");
    }

    var preceding = symbolDirectives.Where(symbol => symbol.Start < directive.SpanStart).ToList();
    var conditionallySet = preceding
        .Where(symbol => symbol.InsideCondition)
        .Select(symbol => symbol.Name)
        .ToHashSet(StringComparer.Ordinal);
    var localDirectives = preceding
        .Where(symbol => !conditionallySet.Contains(symbol.Name))
        .ToList();
    var localSymbols = localDirectives.Select(symbol => symbol.Name).ToHashSet(StringComparer.Ordinal);
    var buildSymbols = condition
        .DescendantNodesAndSelf()
        .OfType<IdentifierNameSyntax>()
        .Select(identifier => identifier.Identifier.ValueText)
        .Where(symbol => !localSymbols.Contains(symbol))
        .Distinct(StringComparer.Ordinal)
        .ToList();
    if (buildSymbols.Count == 0)
    {
        return null;
    }

    const int MaxEnumeratedBuildSymbols = 12;
    var canBeTrue = buildSymbols.Count > MaxEnumeratedBuildSymbols
        || ConditionCanBeTrue(condition, localDirectives, buildSymbols);
    return new DirectiveEdit(condition.Span.Start, condition.Span.Length, canBeTrue ? "true" : "false");
}


static bool ConditionCanBeTrue(ExpressionSyntax condition, List<SymbolDirective> localDirectives, List<string> buildSymbols)

{
    for (var assignment = 0; assignment < 1 << buildSymbols.Count; assignment++)
    {
        var probe = new StringBuilder();
        for (var bit = 0; bit < buildSymbols.Count; bit++)
        {
            if ((assignment & (1 << bit)) != 0)
            {
                probe.Append("#define ").Append(buildSymbols[bit]).Append('\n');
            }
        }

        foreach (var local in localDirectives)
        {
            probe.Append(local.Keyword).Append(' ').Append(local.Name).Append('\n');
        }

        probe.Append("#if ").Append(condition.ToString()).Append("\nclass Probe {}\n#endif\n");
        var taken = CSharpSyntaxTree.ParseText(probe.ToString())
            .GetRoot()
            .DescendantTrivia(descendIntoTrivia: true)
            .Select(trivia => trivia.GetStructure())
            .OfType<IfDirectiveTriviaSyntax>()
            .Any(probeDirective => probeDirective.BranchTaken);
        if (taken)
        {
            return true;
        }
    }

    return false;
}


static string ApplyDirectiveEdits(string content, List<DirectiveEdit> edits)
{
    edits.Sort((left, right) => right.Start.CompareTo(left.Start));
    var builder = new StringBuilder(content);
    foreach (var (start, length, replacement) in edits)
    {
        builder.Remove(start, length);
        builder.Insert(start, replacement);
    }

    return builder.ToString();
}

static List<string> CollectImports(CompilationUnitSyntax root)
{
    var imports = new SortedSet<string>(StringComparer.Ordinal);
    foreach (var directive in root.DescendantNodes().OfType<UsingDirectiveSyntax>())
    {
        if (directive.UnsafeKeyword.IsKind(SyntaxKind.UnsafeKeyword))
        {
            continue;
        }

        var externAliases = CollectVisibleExternAliases(directive);
        var specifier = ExtractUsingSpecifier(directive.NamespaceOrType, externAliases, directive.Alias is not null);
        if (!string.IsNullOrEmpty(specifier))
        {
            imports.Add(specifier);
        }
    }

    return imports.ToList();
}

static HashSet<string> CollectVisibleExternAliases(UsingDirectiveSyntax directive)
{
    var aliases = new HashSet<string>(StringComparer.Ordinal);
    foreach (var ancestor in directive.Ancestors())
    {
        var externs = ancestor switch
        {
            BaseNamespaceDeclarationSyntax ns => ns.Externs,
            CompilationUnitSyntax unit => unit.Externs,
            _ => default,
        };
        foreach (var ext in externs)
        {
            aliases.Add(ext.Identifier.ValueText);
        }
    }

    return aliases;
}

static string? ExtractUsingSpecifier(TypeSyntax? type, IReadOnlySet<string> externAliases, bool isAlias)
{
    while (true)
    {
        switch (type)
        {
            case NullableTypeSyntax nullable:
                type = nullable.ElementType;
                continue;
            case ArrayTypeSyntax array:
                type = array.ElementType;
                continue;
            case PointerTypeSyntax pointer:
                type = pointer.ElementType;
                continue;
            case IdentifierNameSyntax identifier
                when isAlias && identifier.Identifier.Text is "dynamic" or "nint" or "nuint":
                return null;
            case NameSyntax name:
                return ExtractName(name, externAliases);
            default:
                return null;
        }
    }
}

static string ExtractName(NameSyntax name, IReadOnlySet<string> externAliases) => name switch
{
    IdentifierNameSyntax identifier => identifier.Identifier.ValueText,
    GenericNameSyntax generic => generic.Identifier.ValueText,
    QualifiedNameSyntax qualified => $"{ExtractName(qualified.Left, externAliases)}.{ExtractName(qualified.Right, externAliases)}",
    AliasQualifiedNameSyntax aliasQualified => aliasQualified.Alias.Identifier.ValueText == "global"
        || externAliases.Contains(aliasQualified.Alias.Identifier.ValueText)
        ? ExtractName(aliasQualified.Name, externAliases)
        : $"{aliasQualified.Alias.Identifier.ValueText}.{ExtractName(aliasQualified.Name, externAliases)}",
    _ => string.Empty,
};

readonly record struct DirectiveEdit(int Start, int Length, string Replacement);

readonly record struct SymbolDirective(int Start, string Name, string Keyword, bool InsideCondition);

sealed record OracleReport(
    [property: JsonPropertyName("path")] string Path,
    [property: JsonPropertyName("functions")] List<int[]>? Functions,
    [property: JsonPropertyName("imports")] List<string>? Imports,
    [property: JsonPropertyName("error")] string? Error
);

sealed class DecisionCounter : CSharpSyntaxWalker
{
    public int Total { get; private set; }

    public override void VisitLocalFunctionStatement(LocalFunctionStatementSyntax node)
    {
    }

    public override void VisitSimpleLambdaExpression(SimpleLambdaExpressionSyntax node)
    {
    }

    public override void VisitParenthesizedLambdaExpression(ParenthesizedLambdaExpressionSyntax node)
    {
    }

    public override void VisitAnonymousMethodExpression(AnonymousMethodExpressionSyntax node)
    {
    }

    public override void VisitIfStatement(IfStatementSyntax node)
    {
        Total++;
        base.VisitIfStatement(node);
    }

    public override void VisitForStatement(ForStatementSyntax node)
    {
        Total++;
        base.VisitForStatement(node);
    }

    public override void VisitForEachStatement(ForEachStatementSyntax node)
    {
        Total++;
        base.VisitForEachStatement(node);
    }

    public override void VisitForEachVariableStatement(ForEachVariableStatementSyntax node)
    {
        Total++;
        base.VisitForEachVariableStatement(node);
    }

    public override void VisitWhileStatement(WhileStatementSyntax node)
    {
        Total++;
        base.VisitWhileStatement(node);
    }

    public override void VisitDoStatement(DoStatementSyntax node)
    {
        Total++;
        base.VisitDoStatement(node);
    }

    public override void VisitCatchClause(CatchClauseSyntax node)
    {
        Total++;
        base.VisitCatchClause(node);
    }

    public override void VisitSwitchSection(SwitchSectionSyntax node)
    {
        if (node.Labels.Count > 0 && node.Labels[^1] is CaseSwitchLabelSyntax or CasePatternSwitchLabelSyntax)
        {
            Total++;
        }

        base.VisitSwitchSection(node);
    }

    public override void VisitSwitchExpressionArm(SwitchExpressionArmSyntax node)
    {
        if (!(node.Pattern is DiscardPatternSyntax && node.WhenClause is null))
        {
            Total++;
        }

        base.VisitSwitchExpressionArm(node);
    }

    public override void VisitConditionalExpression(ConditionalExpressionSyntax node)
    {
        Total++;
        base.VisitConditionalExpression(node);
    }

    public override void VisitBinaryExpression(BinaryExpressionSyntax node)
    {
        if (node.Kind() is SyntaxKind.LogicalAndExpression or SyntaxKind.LogicalOrExpression or SyntaxKind.CoalesceExpression)
        {
            Total++;
        }

        base.VisitBinaryExpression(node);
    }

    public override void VisitAssignmentExpression(AssignmentExpressionSyntax node)
    {
        if (node.IsKind(SyntaxKind.CoalesceAssignmentExpression))
        {
            Total++;
        }

        base.VisitAssignmentExpression(node);
    }

    public override void VisitBinaryPattern(BinaryPatternSyntax node)
    {
        if (node.Kind() is SyntaxKind.AndPattern or SyntaxKind.OrPattern)
        {
            Total++;
        }

        base.VisitBinaryPattern(node);
    }
}

sealed class FunctionCollector(SyntaxTree tree) : CSharpSyntaxWalker
{
    public List<int[]> Functions { get; } = [];

    public void Collect(CompilationUnitSyntax root)
    {
        Visit(root);
        var globals = root.Members.OfType<GlobalStatementSyntax>().ToList();
        if (globals.Count > 0)
        {
            var startLine = LineOf(globals[0].GetFirstToken());
            var endLine = EndLineOf(globals[^1].GetLastToken());
            var counter = new DecisionCounter();
            foreach (var global in globals)
            {
                counter.Visit(global);
            }

            Functions.Add([startLine, endLine, counter.Total]);
        }
    }

    public override void Visit(SyntaxNode? node)
    {
        if (node is not null && TryExtractCallable(node, out var attributes, out var body))
        {
            RecordBody(node, attributes, body);
        }

        base.Visit(node);
    }

    private static bool TryExtractCallable(
        SyntaxNode node,
        out SyntaxList<AttributeListSyntax> attributes,
        out SyntaxNode? body)
    {
        (attributes, body) = node switch
        {
            BaseMethodDeclarationSyntax method => (method.AttributeLists, CoalesceBody(method.Body, method.ExpressionBody)),
            PropertyDeclarationSyntax property => (property.AttributeLists, property.ExpressionBody),
            IndexerDeclarationSyntax indexer => (indexer.AttributeLists, indexer.ExpressionBody),
            AccessorDeclarationSyntax accessor => (accessor.AttributeLists, CoalesceBody(accessor.Body, accessor.ExpressionBody)),
            LocalFunctionStatementSyntax local => (local.AttributeLists, CoalesceBody(local.Body, local.ExpressionBody)),
            LambdaExpressionSyntax lambda => (lambda.AttributeLists, lambda.Body),
            AnonymousMethodExpressionSyntax anonymous => (default, anonymous.Block),
            _ => (default, null),
        };
        return body is not null;
    }

    private static SyntaxNode? CoalesceBody(BlockSyntax? block, ArrowExpressionClauseSyntax? expressionBody) =>
        (SyntaxNode?)block ?? expressionBody;

    private void RecordBody(SyntaxNode node, SyntaxList<AttributeListSyntax> attributes, SyntaxNode? body)
    {
        if (body is null)
        {
            return;
        }

        var firstToken = attributes.Count > 0
            ? attributes[^1].GetLastToken().GetNextToken()
            : node.GetFirstToken();
        var lastToken = node.GetLastToken();
        var counter = new DecisionCounter();
        counter.Visit(body);
        Functions.Add([LineOf(firstToken), EndLineOf(lastToken), counter.Total]);
    }

    private int LineOf(SyntaxToken token) => tree.GetLineSpan(token.Span).StartLinePosition.Line + 1;

    private int EndLineOf(SyntaxToken token) => tree.GetLineSpan(token.Span).EndLinePosition.Line + 1;
}
