using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Serialization;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Text;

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
    var edits = new List<(TextSpan Span, string Replacement)>();
    foreach (var trivia in initial.GetRoot().DescendantTrivia(descendIntoTrivia: true))
    {
        if (!trivia.HasStructure)
        {
            continue;
        }

        ExpressionSyntax? condition = trivia.GetStructure() switch
        {
            IfDirectiveTriviaSyntax ifDirective => ifDirective.Condition,
            ElifDirectiveTriviaSyntax elifDirective => elifDirective.Condition,
            _ => null,
        };
        if (condition is null || condition.IsMissing)
        {
            continue;
        }

        var normalized = new string(condition.ToString().Where(character => !char.IsWhiteSpace(character)).ToArray());
        var active = normalized is not ("false" or "!true" or "0" or "(false)");
        edits.Add((condition.Span, active ? "true" : "false"));
    }

    if (edits.Count == 0)
    {
        return initial;
    }

    edits.Sort((left, right) => right.Span.Start.CompareTo(left.Span.Start));
    var builder = new StringBuilder(content);
    foreach (var (span, replacement) in edits)
    {
        builder.Remove(span.Start, span.Length);
        builder.Insert(span.Start, replacement);
    }

    return CSharpSyntaxTree.ParseText(builder.ToString(), parseOptions, path);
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

        var specifier = ExtractUsingSpecifier(directive.NamespaceOrType);
        if (!string.IsNullOrEmpty(specifier))
        {
            imports.Add(specifier);
        }
    }

    return imports.ToList();
}

static string? ExtractUsingSpecifier(TypeSyntax? type)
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
            case NameSyntax name:
                return ExtractName(name);
            default:
                return null;
        }
    }
}

static string ExtractName(NameSyntax name) => name switch
{
    IdentifierNameSyntax identifier => identifier.Identifier.ValueText,
    GenericNameSyntax generic => generic.Identifier.ValueText,
    QualifiedNameSyntax qualified => $"{ExtractName(qualified.Left)}.{ExtractName(qualified.Right)}",
    AliasQualifiedNameSyntax aliasQualified => aliasQualified.Alias.Identifier.ValueText == "global"
        ? ExtractName(aliasQualified.Name)
        : $"{aliasQualified.Alias.Identifier.ValueText}.{ExtractName(aliasQualified.Name)}",
    _ => string.Empty,
};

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

    public override void VisitMethodDeclaration(MethodDeclarationSyntax node)
    {
        RecordBody(node, node.AttributeLists, (SyntaxNode?)node.Body ?? node.ExpressionBody);
        base.VisitMethodDeclaration(node);
    }

    public override void VisitConstructorDeclaration(ConstructorDeclarationSyntax node)
    {
        RecordBody(node, node.AttributeLists, (SyntaxNode?)node.Body ?? node.ExpressionBody);
        base.VisitConstructorDeclaration(node);
    }

    public override void VisitDestructorDeclaration(DestructorDeclarationSyntax node)
    {
        RecordBody(node, node.AttributeLists, (SyntaxNode?)node.Body ?? node.ExpressionBody);
        base.VisitDestructorDeclaration(node);
    }

    public override void VisitOperatorDeclaration(OperatorDeclarationSyntax node)
    {
        RecordBody(node, node.AttributeLists, (SyntaxNode?)node.Body ?? node.ExpressionBody);
        base.VisitOperatorDeclaration(node);
    }

    public override void VisitConversionOperatorDeclaration(ConversionOperatorDeclarationSyntax node)
    {
        RecordBody(node, node.AttributeLists, (SyntaxNode?)node.Body ?? node.ExpressionBody);
        base.VisitConversionOperatorDeclaration(node);
    }

    public override void VisitPropertyDeclaration(PropertyDeclarationSyntax node)
    {
        if (node.ExpressionBody is not null)
        {
            RecordBody(node, node.AttributeLists, node.ExpressionBody);
        }

        base.VisitPropertyDeclaration(node);
    }

    public override void VisitIndexerDeclaration(IndexerDeclarationSyntax node)
    {
        if (node.ExpressionBody is not null)
        {
            RecordBody(node, node.AttributeLists, node.ExpressionBody);
        }

        base.VisitIndexerDeclaration(node);
    }

    public override void VisitAccessorDeclaration(AccessorDeclarationSyntax node)
    {
        RecordBody(node, node.AttributeLists, (SyntaxNode?)node.Body ?? node.ExpressionBody);
        base.VisitAccessorDeclaration(node);
    }

    public override void VisitLocalFunctionStatement(LocalFunctionStatementSyntax node)
    {
        RecordBody(node, node.AttributeLists, (SyntaxNode?)node.Body ?? node.ExpressionBody);
        base.VisitLocalFunctionStatement(node);
    }

    public override void VisitSimpleLambdaExpression(SimpleLambdaExpressionSyntax node)
    {
        RecordBody(node, node.AttributeLists, node.Body);
        base.VisitSimpleLambdaExpression(node);
    }

    public override void VisitParenthesizedLambdaExpression(ParenthesizedLambdaExpressionSyntax node)
    {
        RecordBody(node, node.AttributeLists, node.Body);
        base.VisitParenthesizedLambdaExpression(node);
    }

    public override void VisitAnonymousMethodExpression(AnonymousMethodExpressionSyntax node)
    {
        RecordBody(node, default, node.Block);
        base.VisitAnonymousMethodExpression(node);
    }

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
