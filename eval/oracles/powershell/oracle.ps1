param(
    [Parameter(Mandatory = $true)]
    [string]$ListingPath
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$jsonOptions = [System.Text.Json.JsonSerializerOptions]::new()
$jsonOptions.Encoder = [System.Text.Encodings.Web.JavaScriptEncoder]::UnsafeRelaxedJsonEscaping
$jsonOptions.DefaultIgnoreCondition = [System.Text.Json.Serialization.JsonIgnoreCondition]::WhenWritingNull

function New-IgnoreCaseSet {
    param([string[]]$Items)
    $set = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($item in $Items) {
        [void]$set.Add($item)
    }
    return ,$set
}

$commonValueFlags = New-IgnoreCaseSet @(
    'erroraction', 'ea', 'warningaction', 'wa', 'informationaction', 'infa',
    'errorvariable', 'ev', 'warningvariable', 'wv', 'outvariable', 'ov',
    'outbuffer', 'ob', 'pipelinevariable', 'pv'
)

$importModuleValueFlags = New-IgnoreCaseSet @(
    'minimumversion', 'maximumversion', 'requiredversion', 'version',
    'prefix', 'function', 'cmdlet', 'variable', 'alias', 'argumentlist',
    'scope', 'pssession', 'cimsession', 'cimresourceuri', 'cimnamespace',
    'assembly', 'moduleinfo'
)

$gciValueFlags = New-IgnoreCaseSet @('exclude', 'depth', 'attributes')

$decisionAstTypeSet = [System.Collections.Generic.HashSet[type]]::new([type[]]@(
    [System.Management.Automation.Language.IfStatementAst],
    [System.Management.Automation.Language.SwitchStatementAst],
    [System.Management.Automation.Language.ForStatementAst],
    [System.Management.Automation.Language.ForEachStatementAst],
    [System.Management.Automation.Language.WhileStatementAst],
    [System.Management.Automation.Language.DoWhileStatementAst],
    [System.Management.Automation.Language.DoUntilStatementAst],
    [System.Management.Automation.Language.CatchClauseAst],
    [System.Management.Automation.Language.TrapStatementAst],
    [System.Management.Automation.Language.PipelineChainAst],
    [System.Management.Automation.Language.TernaryExpressionAst],
    [System.Management.Automation.Language.BinaryExpressionAst],
    [System.Management.Automation.Language.AssignmentStatementAst]
))

$logicalBinaryOps = [System.Collections.Generic.HashSet[System.Management.Automation.Language.TokenKind]]::new(
    [System.Management.Automation.Language.TokenKind[]]@(
        [System.Management.Automation.Language.TokenKind]::And,
        [System.Management.Automation.Language.TokenKind]::Or,
        [System.Management.Automation.Language.TokenKind]::Xor,
        [System.Management.Automation.Language.TokenKind]::QuestionQuestion
    )
)

$triviaTokenKinds = [System.Collections.Generic.HashSet[System.Management.Automation.Language.TokenKind]]::new(
    [System.Management.Automation.Language.TokenKind[]]@(
        [System.Management.Automation.Language.TokenKind]::Comment,
        [System.Management.Automation.Language.TokenKind]::NewLine,
        [System.Management.Automation.Language.TokenKind]::LineContinuation,
        [System.Management.Automation.Language.TokenKind]::EndOfInput
    )
)

$gciCommandNames = New-IgnoreCaseSet @('Get-ChildItem', 'gci', 'dir', 'ls')
$joinPathParamNames = New-IgnoreCaseSet @('Path', 'ChildPath', 'AdditionalChildPath')
$gciPathParamNames = New-IgnoreCaseSet @('Path', 'LiteralPath')
$gciFilterParamNames = New-IgnoreCaseSet @('Filter', 'Include')
$importNameParamNames = New-IgnoreCaseSet @('Name', 'FullyQualifiedName')

function Test-BoundaryAst {
    param([System.Management.Automation.Language.Ast]$Node)
    return (
        $Node -is [System.Management.Automation.Language.FunctionDefinitionAst] -or
        $Node -is [System.Management.Automation.Language.ConfigurationDefinitionAst] -or
        $Node -is [System.Management.Automation.Language.FunctionMemberAst] -or
        $Node -is [System.Management.Automation.Language.TypeDefinitionAst]
    )
}

function Test-InsideNestedBoundary {
    param(
        [System.Management.Automation.Language.Ast]$Node,
        [System.Management.Automation.Language.Ast]$Root
    )
    $parent = $Node.Parent
    while ($null -ne $parent -and -not [object]::ReferenceEquals($parent, $Root)) {
        if (Test-BoundaryAst $parent) {
            return $true
        }
        $parent = $parent.Parent
    }
    return $false
}

function Get-NodeDecisionWeight {
    param([System.Management.Automation.Language.Ast]$Node)
    if ($Node -is [System.Management.Automation.Language.IfStatementAst]) {
        return $Node.Clauses.Count
    }
    if ($Node -is [System.Management.Automation.Language.SwitchStatementAst]) {
        return $Node.Clauses.Count
    }
    if ($Node -is [System.Management.Automation.Language.BinaryExpressionAst]) {
        if ($logicalBinaryOps.Contains($Node.Operator)) {
            return 1
        }
        return 0
    }
    if ($Node -is [System.Management.Automation.Language.AssignmentStatementAst]) {
        if ($Node.Operator -eq [System.Management.Automation.Language.TokenKind]::QuestionQuestionEquals) {
            return 1
        }
        return 0
    }
    return 1
}

function Get-DecisionCount {
    param([System.Management.Automation.Language.Ast]$Root)
    $total = 0
    $nodes = $Root.FindAll({
        param($candidate)
        return $decisionAstTypeSet.Contains($candidate.GetType())
    }, $true)

    foreach ($node in $nodes) {
        if ([object]::ReferenceEquals($node, $Root)) {
            continue
        }
        if (Test-InsideNestedBoundary -Node $node -Root $Root) {
            continue
        }
        $total += Get-NodeDecisionWeight $node
    }
    return $total
}

function ConvertTo-NormalizedSlashes {
    param([string]$Raw)
    $replaced = $Raw.Trim().Replace('\', '/')
    if ($replaced -eq '.' -or $replaced -eq '..') {
        return $replaced
    }
    if ($replaced.StartsWith('./', [System.StringComparison]::Ordinal) -or $replaced.StartsWith('../', [System.StringComparison]::Ordinal)) {
        $builder = [System.Text.StringBuilder]::new($replaced.Length)
        $prevSlash = $false
        foreach ($ch in $replaced.ToCharArray()) {
            if ($ch -eq '/' -and $prevSlash) {
                continue
            }
            $prevSlash = ($ch -eq '/')
            [void]$builder.Append($ch)
        }
        return $builder.ToString()
    }
    return $replaced
}

function Test-WindowsDrivePath {
    param([string]$PathValue)
    return (
        $PathValue.Length -ge 3 -and
        [char]::IsLetter($PathValue[0]) -and
        $PathValue[1] -eq ':' -and
        ($PathValue[2] -eq '/' -or $PathValue[2] -eq '\')
    )
}

function Test-PsExtension {
    param([string]$PathValue)
    $dot = $PathValue.LastIndexOf('.')
    if ($dot -le 0) {
        return $false
    }
    $ext = $PathValue.Substring($dot + 1)
    return (
        $ext.Equals('ps1', [System.StringComparison]::OrdinalIgnoreCase) -or
        $ext.Equals('psm1', [System.StringComparison]::OrdinalIgnoreCase) -or
        $ext.Equals('psd1', [System.StringComparison]::OrdinalIgnoreCase)
    )
}

function Test-PsScriptExtension {
    param([string]$PathValue)
    $dot = $PathValue.LastIndexOf('.')
    if ($dot -le 0) {
        return $false
    }
    $ext = $PathValue.Substring($dot + 1)
    return (
        $ext.Equals('ps1', [System.StringComparison]::OrdinalIgnoreCase) -or
        $ext.Equals('psm1', [System.StringComparison]::OrdinalIgnoreCase)
    )
}

function ConvertTo-RelativePrefix {
    param([string]$PathValue)
    if (
        $PathValue.StartsWith('./', [System.StringComparison]::Ordinal) -or
        $PathValue.StartsWith('../', [System.StringComparison]::Ordinal) -or
        $PathValue.StartsWith('/', [System.StringComparison]::Ordinal) -or
        (Test-WindowsDrivePath $PathValue)
    ) {
        return $PathValue
    }
    return './' + $PathValue
}

function Test-RelativeOrPsFile {
    param([string]$PathValue)
    $norm = ConvertTo-NormalizedSlashes $PathValue
    return (
        $norm.StartsWith('./', [System.StringComparison]::Ordinal) -or
        $norm.StartsWith('../', [System.StringComparison]::Ordinal) -or
        $norm.Contains('/') -or
        (Test-PsExtension $norm)
    )
}

function Test-RelativePsScript {
    param([string]$PathValue)
    $norm = ConvertTo-NormalizedSlashes $PathValue
    return (
        (
            $norm.StartsWith('./', [System.StringComparison]::Ordinal) -or
            $norm.StartsWith('../', [System.StringComparison]::Ordinal) -or
            $norm.Contains('/')
        ) -and
        (Test-PsScriptExtension $norm)
    )
}

function ConvertTo-NormalizedModuleSpecifier {
    param([string]$Raw)
    if ([string]::IsNullOrWhiteSpace($Raw)) {
        return $null
    }
    $trimmed = $Raw.Trim()
    if ($trimmed.StartsWith('$', [System.StringComparison]::Ordinal)) {
        return $null
    }
    $norm = ConvertTo-NormalizedSlashes $trimmed
    if (
        $norm.StartsWith('./', [System.StringComparison]::Ordinal) -or
        $norm.StartsWith('../', [System.StringComparison]::Ordinal) -or
        $norm.StartsWith('/', [System.StringComparison]::Ordinal) -or
        $norm.Contains('/') -or
        (Test-PsExtension $norm)
    ) {
        return ConvertTo-RelativePrefix $norm
    }
    return $norm
}

function Join-NormalizedSegments {
    param([string]$Base, [string]$Child)
    $cleanBase = $Base.TrimEnd('/')
    $cleanChild = $Child
    while ($cleanChild.StartsWith('./', [System.StringComparison]::Ordinal)) {
        $cleanChild = $cleanChild.Substring(2)
    }
    $cleanChild = $cleanChild.TrimStart('/').TrimEnd('/')
    if ([string]::IsNullOrEmpty($cleanBase)) {
        return $cleanChild
    }
    if ([string]::IsNullOrEmpty($cleanChild)) {
        return $cleanBase
    }
    return $cleanBase + '/' + $cleanChild
}

function Merge-PathParts {
    param([string]$Left, [string]$Right)
    $l = $Left.TrimEnd('/')
    $r = $Right.TrimStart('/')
    if ([string]::IsNullOrEmpty($l)) {
        return $Right
    }
    if ([string]::IsNullOrEmpty($r)) {
        return $l
    }
    return $l + '/' + $r
}

function Resolve-PsScriptRootPrefix {
    param([string]$Value)
    foreach ($prefix in @('$($psscriptroot)', '${psscriptroot}', '$psscriptroot')) {
        if ($Value.Length -ge $prefix.Length -and $Value.Substring(0, $prefix.Length).Equals($prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
            $rest = $Value.Substring($prefix.Length)
            if ($rest.Length -eq 0 -or $rest[0] -eq '/' -or $rest[0] -eq '\') {
                return '.' + $rest
            }
        }
    }
    return $Value
}

function Test-UnescapedVariableInString {
    param([string]$Value)
    for ($i = 0; $i -lt $Value.Length; $i++) {
        if ($Value[$i] -eq '$' -and ($i + 1) -lt $Value.Length) {
            $next = $Value[$i + 1]
            if ([char]::IsLetter($next) -or $next -eq '_' -or $next -eq '{' -or $next -eq '(' -or $next -eq '?') {
                return $true
            }
        }
    }
    return $false
}

function Step-UnwrapExpressionAst {
    param([System.Management.Automation.Language.Ast]$Node)
    if ($Node -is [System.Management.Automation.Language.ParenExpressionAst]) {
        $pipe = $Node.Pipeline
        if ($pipe -is [System.Management.Automation.Language.PipelineAst] -and $pipe.PipelineElements.Count -eq 1) {
            return $pipe.PipelineElements[0]
        }
        return $null
    }
    if ($Node -is [System.Management.Automation.Language.CommandExpressionAst]) {
        return $Node.Expression
    }
    if ($Node -is [System.Management.Automation.Language.PipelineAst] -and $Node.PipelineElements.Count -eq 1) {
        return $Node.PipelineElements[0]
    }
    return $null
}

function Unwrap-SingleExpressionAst {
    param([System.Management.Automation.Language.Ast]$Node)
    $current = $Node
    while ($null -ne $current) {
        $next = Step-UnwrapExpressionAst $current
        if ($null -eq $next) {
            break
        }
        $current = $next
    }
    return $current
}

function Resolve-StringConstantPath {
    param(
        [System.Management.Automation.Language.StringConstantExpressionAst]$Expr,
        [bool]$AllowWildcard
    )
    $val = $Expr.Value
    if ([string]::IsNullOrEmpty($val)) {
        return $null
    }
    if (-not $AllowWildcard -and $val.Contains('*')) {
        return $null
    }
    if ($Expr.StringConstantType -eq [System.Management.Automation.Language.StringConstantType]::BareWord) {
        if ((Test-RelativeOrPsFile $val) -or $val -eq '.' -or $val -eq '..') {
            return ConvertTo-NormalizedSlashes $val
        }
        return $null
    }
    return ConvertTo-NormalizedSlashes $val
}

function Resolve-ExpandableStringPath {
    param(
        [System.Management.Automation.Language.ExpandableStringExpressionAst]$Expr,
        [bool]$AllowWildcard
    )
    $rawVal = $Expr.Value
    $replaced = Resolve-PsScriptRootPrefix $rawVal
    if ($Expr.NestedExpressions.Count -gt 0 -and $replaced -eq $rawVal) {
        return $null
    }
    if (Test-UnescapedVariableInString $replaced) {
        return $null
    }
    if (-not $AllowWildcard -and $replaced.Contains('*')) {
        return $null
    }
    return ConvertTo-NormalizedSlashes $replaced
}

function Resolve-CommandPathAst {
    param(
        [System.Management.Automation.Language.CommandAst]$Command,
        [bool]$AllowWildcard
    )
    $name = $Command.GetCommandName()
    if ($null -eq $name) {
        return $null
    }
    if ($name.Equals('Join-Path', [System.StringComparison]::OrdinalIgnoreCase)) {
        return Resolve-JoinPathAst -Command $Command -AllowWildcard $AllowWildcard
    }
    if ($name.Equals('Split-Path', [System.StringComparison]::OrdinalIgnoreCase)) {
        return Resolve-SplitPathAst -Command $Command
    }
    return $null
}

function Resolve-BinaryPathAst {
    param(
        [System.Management.Automation.Language.BinaryExpressionAst]$Expr,
        [bool]$AllowWildcard
    )
    if ($Expr.Operator -ne [System.Management.Automation.Language.TokenKind]::Plus) {
        return $null
    }
    $left = Resolve-PathAst -Node $Expr.Left -AllowWildcard $AllowWildcard
    $right = Resolve-PathAst -Node $Expr.Right -AllowWildcard $AllowWildcard
    if ($null -eq $left -or $null -eq $right) {
        return $null
    }
    return Merge-PathParts -Left $left -Right $right
}

function Resolve-PathAst {
    param(
        [System.Management.Automation.Language.Ast]$Node,
        [bool]$AllowWildcard = $false
    )
    $expr = Unwrap-SingleExpressionAst $Node
    if ($null -eq $expr) {
        return $null
    }
    if ($expr -is [System.Management.Automation.Language.VariableExpressionAst]) {
        if ($expr.VariablePath.UserPath.Equals('PSScriptRoot', [System.StringComparison]::OrdinalIgnoreCase)) {
            return '.'
        }
        return $null
    }
    if ($expr -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
        return Resolve-StringConstantPath -Expr $expr -AllowWildcard $AllowWildcard
    }
    if ($expr -is [System.Management.Automation.Language.ExpandableStringExpressionAst]) {
        return Resolve-ExpandableStringPath -Expr $expr -AllowWildcard $AllowWildcard
    }
    if ($expr -is [System.Management.Automation.Language.BinaryExpressionAst]) {
        return Resolve-BinaryPathAst -Expr $expr -AllowWildcard $AllowWildcard
    }
    if ($expr -is [System.Management.Automation.Language.CommandAst]) {
        return Resolve-CommandPathAst -Command $expr -AllowWildcard $AllowWildcard
    }
    return $null
}

function Resolve-JoinSegmentAst {
    param(
        [System.Management.Automation.Language.Ast]$Node,
        [bool]$AllowWildcard = $false
    )
    $path = Resolve-PathAst -Node $Node -AllowWildcard $AllowWildcard
    if ($null -ne $path) {
        return $path
    }
    $expr = Unwrap-SingleExpressionAst $Node
    if ($expr -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
        $val = $expr.Value
        if (-not $AllowWildcard -and $val.Contains('*')) {
            return $null
        }
        return ConvertTo-NormalizedSlashes $val
    }
    return $null
}

function Read-ParameterArgument {
    param(
        [System.Management.Automation.Language.CommandParameterAst]$Param,
        [object]$Elements,
        [ref]$Index
    )
    if ($null -ne $Param.Argument) {
        return $Param.Argument
    }
    $nextIndex = $Index.Value + 1
    if ($nextIndex -ge $Elements.Count) {
        return $null
    }
    $Index.Value = $nextIndex
    return $Elements[$nextIndex]
}

function Resolve-JoinPathElement {
    param(
        [object]$Elements,
        [ref]$Index,
        [bool]$AllowWildcard
    )
    $elem = $Elements[$Index.Value]
    if (-not ($elem -is [System.Management.Automation.Language.CommandParameterAst])) {
        $seg = Resolve-JoinSegmentAst -Node $elem -AllowWildcard $AllowWildcard
        return @{ Skip = $false; Segment = $seg }
    }
    $pname = $elem.ParameterName
    if ($pname.Equals('Resolve', [System.StringComparison]::OrdinalIgnoreCase)) {
        return @{ Skip = $true; Segment = $null }
    }
    if (-not $joinPathParamNames.Contains($pname)) {
        return @{ Skip = $false; Segment = $null }
    }
    $argNode = Read-ParameterArgument -Param $elem -Elements $Elements -Index $Index
    if ($null -eq $argNode) {
        return @{ Skip = $false; Segment = $null }
    }
    $seg = Resolve-JoinSegmentAst -Node $argNode -AllowWildcard $AllowWildcard
    return @{ Skip = $false; Segment = $seg }
}

function Resolve-JoinPathAst {
    param(
        [System.Management.Automation.Language.CommandAst]$Command,
        [bool]$AllowWildcard = $false
    )
    $parts = [System.Collections.Generic.List[string]]::new()
    $elems = $Command.CommandElements
    for ($i = 1; $i -lt $elems.Count; $i++) {
        $step = Resolve-JoinPathElement -Elements $elems -Index ([ref]$i) -AllowWildcard $AllowWildcard
        if ($step.Skip) {
            continue
        }
        if ($null -eq $step.Segment) {
            return $null
        }
        $parts.Add($step.Segment)
    }
    if ($parts.Count -eq 0) {
        return $null
    }
    $joined = $parts[0]
    for ($j = 1; $j -lt $parts.Count; $j++) {
        $joined = Join-NormalizedSegments -Base $joined -Child $parts[$j]
    }
    return $joined
}

function Apply-SplitPathElement {
    param(
        [object]$Elements,
        [ref]$Index,
        [hashtable]$State
    )
    $elem = $Elements[$Index.Value]
    if (-not ($elem -is [System.Management.Automation.Language.CommandParameterAst])) {
        if ($null -eq $State.Target) {
            $State.Target = Resolve-PathAst -Node $elem -AllowWildcard $false
        }
        return $true
    }
    $pname = $elem.ParameterName
    if ($pname.Equals('Parent', [System.StringComparison]::OrdinalIgnoreCase)) {
        $State.SawParent = $true
        return $true
    }
    if ($pname.Equals('Path', [System.StringComparison]::OrdinalIgnoreCase)) {
        $argNode = Read-ParameterArgument -Param $elem -Elements $Elements -Index $Index
        if ($null -ne $argNode) {
            $State.Target = Resolve-PathAst -Node $argNode -AllowWildcard $false
        }
        return $true
    }
    return $false
}

function Resolve-SplitPathAst {
    param([System.Management.Automation.Language.CommandAst]$Command)
    $state = @{ SawParent = $false; Target = $null }
    $elems = $Command.CommandElements
    for ($i = 1; $i -lt $elems.Count; $i++) {
        if (-not (Apply-SplitPathElement -Elements $elems -Index ([ref]$i) -State $state)) {
            return $null
        }
    }
    if ($state.SawParent -and $state.Target -eq '.') {
        return '..'
    }
    return $null
}

function Extract-ModuleNameFromHashtable {
    param([System.Management.Automation.Language.HashtableAst]$Table)
    foreach ($pair in $Table.KeyValuePairs) {
        $keyNode = $pair.Item1
        if (-not ($keyNode -is [System.Management.Automation.Language.StringConstantExpressionAst])) {
            continue
        }
        if (-not $keyNode.Value.Equals('ModuleName', [System.StringComparison]::OrdinalIgnoreCase)) {
            continue
        }
        $valExpr = Unwrap-SingleExpressionAst $pair.Item2
        if ($valExpr -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
            return ConvertTo-NormalizedModuleSpecifier $valExpr.Value
        }
    }
    return $null
}

function Add-NormalizedImport {
    param(
        [string]$Raw,
        [System.Collections.Generic.HashSet[string]]$Imports
    )
    $norm = ConvertTo-NormalizedModuleSpecifier $Raw
    if ($null -ne $norm) {
        [void]$Imports.Add($norm)
    }
}

function Add-ImportCollectionFromAst {
    param(
        [System.Management.Automation.Language.Ast]$Expr,
        [System.Collections.Generic.HashSet[string]]$Imports
    )
    if ($Expr -is [System.Management.Automation.Language.ArrayLiteralAst]) {
        foreach ($item in $Expr.Elements) {
            Add-ImportTargetsFromAst -Node $item -Imports $Imports
        }
        return $true
    }
    if ($Expr -is [System.Management.Automation.Language.ArrayExpressionAst]) {
        foreach ($stmt in $Expr.SubExpression.Statements) {
            Add-ImportTargetsFromAst -Node $stmt -Imports $Imports
        }
        return $true
    }
    if ($Expr -is [System.Management.Automation.Language.HashtableAst]) {
        $modName = Extract-ModuleNameFromHashtable $Expr
        if ($null -ne $modName) {
            [void]$Imports.Add($modName)
        }
        return $true
    }
    return $false
}

function Add-ImportTargetsFromAst {
    param(
        [System.Management.Automation.Language.Ast]$Node,
        [System.Collections.Generic.HashSet[string]]$Imports
    )
    $expr = Unwrap-SingleExpressionAst $Node
    if ($null -eq $expr) {
        return
    }
    if (Add-ImportCollectionFromAst -Expr $expr -Imports $Imports) {
        return
    }
    $resolvedPath = Resolve-PathAst -Node $expr -AllowWildcard $false
    if ($null -ne $resolvedPath) {
        Add-NormalizedImport -Raw $resolvedPath -Imports $Imports
        return
    }
    if ($expr -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
        Add-NormalizedImport -Raw $expr.Value -Imports $Imports
    }
}

function Test-DynamicTargetAst {
    param([System.Management.Automation.Language.Ast]$Node)
    $expr = Unwrap-SingleExpressionAst $Node
    return (
        $expr -is [System.Management.Automation.Language.VariableExpressionAst] -or
        $expr -is [System.Management.Automation.Language.ExpandableStringExpressionAst] -or
        $expr -is [System.Management.Automation.Language.SubExpressionAst] -or
        $expr -is [System.Management.Automation.Language.MemberExpressionAst]
    )
}

function Resolve-SimpleStringAst {
    param([System.Management.Automation.Language.Ast]$Node)
    $expr = Unwrap-SingleExpressionAst $Node
    if ($expr -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
        return $expr.Value
    }
    return $null
}

function Apply-GciPathParam {
    param(
        [System.Management.Automation.Language.CommandParameterAst]$Param,
        [object]$Elements,
        [ref]$Index,
        [hashtable]$State
    )
    $argNode = Read-ParameterArgument -Param $Param -Elements $Elements -Index $Index
    if ($null -eq $argNode) {
        return
    }
    $extracted = Resolve-PathAst -Node $argNode -AllowWildcard $true
    if ($null -ne $extracted) {
        $State.PathArg = $extracted
    }
}

function Apply-GciFilterParam {
    param(
        [System.Management.Automation.Language.CommandParameterAst]$Param,
        [object]$Elements,
        [ref]$Index,
        [hashtable]$State
    )
    $argNode = Read-ParameterArgument -Param $Param -Elements $Elements -Index $Index
    if ($null -eq $argNode) {
        return
    }
    $extracted = Resolve-SimpleStringAst $argNode
    if ($null -ne $extracted) {
        $State.FilterArg = $extracted
    }
}

function Apply-GciParameter {
    param(
        [System.Management.Automation.Language.CommandParameterAst]$Param,
        [object]$Elements,
        [ref]$Index,
        [hashtable]$State
    )
    $pname = $Param.ParameterName
    if ($pname.Equals('Recurse', [System.StringComparison]::OrdinalIgnoreCase)) {
        $State.Recurse = $true
        return
    }
    if ($gciPathParamNames.Contains($pname)) {
        Apply-GciPathParam -Param $Param -Elements $Elements -Index $Index -State $State
        return
    }
    if ($gciFilterParamNames.Contains($pname)) {
        Apply-GciFilterParam -Param $Param -Elements $Elements -Index $Index -State $State
        return
    }
    if ($null -eq $Param.Argument -and ($gciValueFlags.Contains($pname) -or $commonValueFlags.Contains($pname))) {
        $Index.Value = $Index.Value + 1
    }
}

function Parse-GciArguments {
    param([System.Management.Automation.Language.CommandAst]$Command)
    $state = @{ PathArg = $null; FilterArg = $null; Recurse = $false }
    $elems = $Command.CommandElements
    for ($i = 1; $i -lt $elems.Count; $i++) {
        $elem = $elems[$i]
        if ($elem -is [System.Management.Automation.Language.CommandParameterAst]) {
            Apply-GciParameter -Param $elem -Elements $elems -Index ([ref]$i) -State $state
            continue
        }
        if ($null -eq $state.PathArg) {
            $extracted = Resolve-PathAst -Node $elem -AllowWildcard $true
            if ($null -ne $extracted) {
                $state.PathArg = $extracted
            }
        }
    }
    return $state
}

function Format-GciGlobSpecifier {
    param([hashtable]$State)
    if ($null -eq $State.PathArg) {
        return $null
    }
    $norm = ConvertTo-NormalizedSlashes $State.PathArg
    $isRelative = (
        $norm.StartsWith('./', [System.StringComparison]::Ordinal) -or
        $norm.StartsWith('../', [System.StringComparison]::Ordinal) -or
        $norm -eq '.'
    )
    if (-not $isRelative) {
        return $null
    }
    $slashIdx = $norm.LastIndexOf('/')
    $hasInlineWildcard = ($slashIdx -ge 0 -and $norm.Substring($slashIdx + 1).Contains('*'))
    $dir = if ($hasInlineWildcard) { $norm.Substring(0, $slashIdx) } else { $norm.TrimEnd('/') }
    $pattern = if ($hasInlineWildcard) { $norm.Substring($slashIdx + 1) } else { $State.FilterArg }
    if ($null -eq $pattern) {
        return $null
    }
    return Build-PsGlobString -Dir $dir -Pattern $pattern -Recurse $State.Recurse
}

function Build-PsGlobString {
    param(
        [string]$Dir,
        [string]$Pattern,
        [bool]$Recurse
    )
    $ext = if ($Pattern.Equals('*.ps1', [System.StringComparison]::OrdinalIgnoreCase)) {
        '*.ps1'
    }
    elseif ($Pattern.Equals('*.psm1', [System.StringComparison]::OrdinalIgnoreCase)) {
        '*.psm1'
    }
    else {
        return $null
    }
    $cleanDir = if ([string]::IsNullOrEmpty($Dir)) { '.' } else { $Dir }
    if ($Recurse) {
        return 'glob:' + $cleanDir + '/**/' + $ext
    }
    return 'glob:' + $cleanDir + '/' + $ext
}

function Get-GciGlobSpecifier {
    param([System.Management.Automation.Language.CommandAst]$Command)
    $state = Parse-GciArguments $Command
    return Format-GciGlobSpecifier $state
}

function Add-RequiresImports {
    param(
        [System.Management.Automation.Language.ScriptBlockAst]$Ast,
        [System.Collections.Generic.HashSet[string]]$Imports
    )
    if ($null -eq $Ast.ScriptRequirements -or $null -eq $Ast.ScriptRequirements.RequiredModules) {
        return
    }
    foreach ($mod in $Ast.ScriptRequirements.RequiredModules) {
        Add-NormalizedImport -Raw $mod.Name -Imports $Imports
    }
}

function Add-UsingModuleImports {
    param(
        [System.Management.Automation.Language.ScriptBlockAst]$Ast,
        [System.Collections.Generic.HashSet[string]]$Imports
    )
    foreach ($usingStmt in $Ast.UsingStatements) {
        if (-not ($usingStmt -is [System.Management.Automation.Language.UsingStatementAst])) {
            continue
        }
        if ($usingStmt.UsingStatementKind -ne [System.Management.Automation.Language.UsingStatementKind]::Module) {
            continue
        }
        if ($null -ne $usingStmt.ModuleSpecification) {
            $modName = Extract-ModuleNameFromHashtable $usingStmt.ModuleSpecification
            if ($null -ne $modName) {
                [void]$Imports.Add($modName)
            }
            continue
        }
        if ($null -ne $usingStmt.Name) {
            Add-NormalizedImport -Raw $usingStmt.Name.Value -Imports $Imports
        }
    }
}

function Process-InvocationOperatorCommand {
    param(
        [System.Management.Automation.Language.CommandAst]$Command,
        [System.Collections.Generic.HashSet[string]]$Imports,
        [hashtable]$State
    )
    if ($Command.CommandElements.Count -eq 0) {
        return
    }
    $targetNode = $Command.CommandElements[0]
    $targetPath = Resolve-PathAst -Node $targetNode -AllowWildcard $false
    $isDot = ($Command.InvocationOperator -eq [System.Management.Automation.Language.TokenKind]::Dot)
    if ($null -eq $targetPath) {
        if ($isDot -and (Test-DynamicTargetAst $targetNode)) {
            $State.HasDynamicDotSource = $true
        }
        return
    }
    $isAllowed = if ($isDot) { Test-RelativeOrPsFile $targetPath } else { Test-RelativePsScript $targetPath }
    if ($isAllowed) {
        [void]$Imports.Add((ConvertTo-RelativePrefix $targetPath))
    }
}

function Apply-ImportModuleParameter {
    param(
        [System.Management.Automation.Language.CommandParameterAst]$Param,
        [object]$Elements,
        [ref]$Index,
        [System.Collections.Generic.HashSet[string]]$Imports
    )
    $pname = $Param.ParameterName
    if ($importNameParamNames.Contains($pname)) {
        $argNode = Read-ParameterArgument -Param $Param -Elements $Elements -Index $Index
        if ($null -ne $argNode) {
            Add-ImportTargetsFromAst -Node $argNode -Imports $Imports
        }
        return
    }
    if ($null -eq $Param.Argument -and ($importModuleValueFlags.Contains($pname) -or $commonValueFlags.Contains($pname))) {
        $Index.Value = $Index.Value + 1
    }
}

function Add-ImportModuleCommand {
    param(
        [System.Management.Automation.Language.CommandAst]$Command,
        [System.Collections.Generic.HashSet[string]]$Imports
    )
    $consumedPositional = $false
    $elems = $Command.CommandElements
    for ($i = 1; $i -lt $elems.Count; $i++) {
        $elem = $elems[$i]
        if ($elem -is [System.Management.Automation.Language.CommandParameterAst]) {
            Apply-ImportModuleParameter -Param $elem -Elements $elems -Index ([ref]$i) -Imports $Imports
            continue
        }
        if (-not $consumedPositional) {
            $consumedPositional = $true
            Add-ImportTargetsFromAst -Node $elem -Imports $Imports
        }
    }
}

function Process-CommandImport {
    param(
        [System.Management.Automation.Language.CommandAst]$Command,
        [System.Collections.Generic.HashSet[string]]$Imports,
        [System.Collections.Generic.HashSet[string]]$GciGlobs,
        [hashtable]$State
    )
    $op = $Command.InvocationOperator
    if ($op -eq [System.Management.Automation.Language.TokenKind]::Dot -or $op -eq [System.Management.Automation.Language.TokenKind]::Ampersand) {
        Process-InvocationOperatorCommand -Command $Command -Imports $Imports -State $State
        return
    }
    $cmdName = $Command.GetCommandName()
    if ([string]::IsNullOrEmpty($cmdName)) {
        return
    }
    if ($cmdName.Equals('Import-Module', [System.StringComparison]::OrdinalIgnoreCase) -or $cmdName.Equals('ipmo', [System.StringComparison]::OrdinalIgnoreCase)) {
        Add-ImportModuleCommand -Command $Command -Imports $Imports
        return
    }
    if ($gciCommandNames.Contains($cmdName)) {
        $glob = Get-GciGlobSpecifier $Command
        if ($null -ne $glob) {
            [void]$GciGlobs.Add($glob)
        }
    }
}

function Get-Imports {
    param([System.Management.Automation.Language.ScriptBlockAst]$Ast)
    $imports = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
    $gciGlobs = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
    $state = @{ HasDynamicDotSource = $false }

    Add-RequiresImports -Ast $Ast -Imports $imports
    Add-UsingModuleImports -Ast $Ast -Imports $imports

    $commands = $Ast.FindAll({
        param($candidate)
        return $candidate -is [System.Management.Automation.Language.CommandAst]
    }, $true)

    foreach ($cmd in $commands) {
        Process-CommandImport -Command $cmd -Imports $imports -GciGlobs $gciGlobs -State $state
    }

    if ($state.HasDynamicDotSource) {
        foreach ($glob in $gciGlobs) {
            [void]$imports.Add($glob)
        }
    }

    $sorted = [System.Collections.Generic.List[string]]::new($imports)
    $sorted.Sort([System.StringComparer]::Ordinal)
    return ,$sorted
}

function Test-CallableAst {
    param([System.Management.Automation.Language.Ast]$Candidate)
    if ($Candidate -is [System.Management.Automation.Language.FunctionMemberAst] -or
        $Candidate -is [System.Management.Automation.Language.ConfigurationDefinitionAst]) {
        return $true
    }
    if ($Candidate -is [System.Management.Automation.Language.FunctionDefinitionAst]) {
        return -not ($Candidate.Parent -is [System.Management.Automation.Language.FunctionMemberAst])
    }
    return $false
}

function Get-CallableFunctions {
    param([System.Management.Automation.Language.ScriptBlockAst]$Ast)
    $functions = [System.Collections.Generic.List[int[]]]::new()
    $callables = $Ast.FindAll({
        param($candidate)
        return Test-CallableAst $candidate
    }, $true)
    foreach ($callable in $callables) {
        $startLine = [int]$callable.Extent.StartLineNumber
        $endLine = [int]$callable.Extent.EndLineNumber
        $decisions = [int](Get-DecisionCount $callable.Body)
        $functions.Add([int[]]@($startLine, $endLine, $decisions))
    }
    return ,$functions
}

function Get-TopExcludedRanges {
    param([System.Management.Automation.Language.ScriptBlockAst]$Ast)
    $excludedRanges = [System.Collections.Generic.List[int[]]]::new()
    $topExcluded = $Ast.FindAll({
        param($candidate)
        return (
            $candidate -is [System.Management.Automation.Language.FunctionDefinitionAst] -or
            $candidate -is [System.Management.Automation.Language.ConfigurationDefinitionAst] -or
            $candidate -is [System.Management.Automation.Language.TypeDefinitionAst]
        )
    }, $true)
    foreach ($node in $topExcluded) {
        if (-not (Test-InsideNestedBoundary -Node $node -Root $Ast)) {
            $excludedRanges.Add([int[]]@([int]$node.Extent.StartOffset, [int]$node.Extent.EndOffset))
        }
    }
    return ,$excludedRanges
}

function Test-OffsetExcluded {
    param(
        [int]$Offset,
        [System.Collections.Generic.List[int[]]]$ExcludedRanges
    )
    foreach ($range in $ExcludedRanges) {
        if ($Offset -ge $range[0] -and $Offset -lt $range[1]) {
            return $true
        }
    }
    return $false
}

function Get-TopLevelLineBounds {
    param(
        [System.Management.Automation.Language.Token[]]$Tokens,
        [System.Collections.Generic.List[int[]]]$ExcludedRanges
    )
    $firstTopLine = 0
    $lastTopLine = 0
    foreach ($tok in $Tokens) {
        if ($triviaTokenKinds.Contains($tok.Kind)) {
            continue
        }
        if (Test-OffsetExcluded -Offset ([int]$tok.Extent.StartOffset) -ExcludedRanges $ExcludedRanges) {
            continue
        }
        $tokStart = [int]$tok.Extent.StartLineNumber
        $tokEnd = [int]$tok.Extent.EndLineNumber
        if ($firstTopLine -eq 0 -or $tokStart -lt $firstTopLine) {
            $firstTopLine = $tokStart
        }
        if ($tokEnd -gt $lastTopLine) {
            $lastTopLine = $tokEnd
        }
    }
    return @{ First = $firstTopLine; Last = $lastTopLine }
}

function Get-Functions {
    param(
        [System.Management.Automation.Language.ScriptBlockAst]$Ast,
        [System.Management.Automation.Language.Token[]]$Tokens
    )
    $functions = Get-CallableFunctions $Ast
    $excludedRanges = Get-TopExcludedRanges $Ast
    $bounds = Get-TopLevelLineBounds -Tokens $Tokens -ExcludedRanges $excludedRanges
    if ($bounds.First -gt 0) {
        $lastLine = if ($bounds.Last -lt $bounds.First) { $bounds.First } else { $bounds.Last }
        $scriptDecisions = [int](Get-DecisionCount $Ast)
        $functions.Add([int[]]@($bounds.First, $lastLine, $scriptDecisions))
    }
    return ,$functions
}

function Invoke-DescribeFile {
    param([string]$RelativePath)
    $record = [System.Collections.Generic.Dictionary[string, object]]::new()
    $record['path'] = $RelativePath
    try {
        $fullPath = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine((Get-Location).ProviderPath, $RelativePath))
        [System.Management.Automation.Language.Token[]]$tokens = $null
        [System.Management.Automation.Language.ParseError[]]$parseErrors = $null
        $ast = [System.Management.Automation.Language.Parser]::ParseFile($fullPath, [ref]$tokens, [ref]$parseErrors)
        if ($null -ne $parseErrors -and $parseErrors.Count -gt 0) {
            $record['error'] = [string]$parseErrors[0].Message
            return $record
        }
        $record['functions'] = Get-Functions -Ast $ast -Tokens $tokens
        $record['imports'] = Get-Imports -Ast $ast
        return $record
    }
    catch {
        $record['error'] = [string]$_.Exception.Message
        return $record
    }
}

$listingBytes = [System.IO.File]::ReadAllBytes($ListingPath)
$listingText = [System.Text.Encoding]::UTF8.GetString($listingBytes)
$paths = $listingText.Split([char]0, [System.StringSplitOptions]::RemoveEmptyEntries)
foreach ($relPath in $paths) {
    $result = Invoke-DescribeFile -RelativePath $relPath
    $line = [System.Text.Json.JsonSerializer]::Serialize($result, $result.GetType(), $jsonOptions)
    [System.Console]::WriteLine($line)
}
