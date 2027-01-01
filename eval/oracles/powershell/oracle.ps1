param(
    [Parameter(Mandatory = $true)]
    [string]$ListingPath
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$jsonOptions = [System.Text.Json.JsonSerializerOptions]::new()
$jsonOptions.Encoder = [System.Text.Encodings.Web.JavaScriptEncoder]::UnsafeRelaxedJsonEscaping
$jsonOptions.DefaultIgnoreCondition = [System.Text.Json.Serialization.JsonIgnoreCondition]::WhenWritingNull

$commonValueFlags = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
foreach ($flag in @(
    'erroraction', 'ea', 'warningaction', 'wa', 'informationaction', 'infa',
    'errorvariable', 'ev', 'warningvariable', 'wv', 'outvariable', 'ov',
    'outbuffer', 'ob', 'pipelinevariable', 'pv'
)) {
    [void]$commonValueFlags.Add($flag)
}

$importModuleValueFlags = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
foreach ($flag in @(
    'minimumversion', 'maximumversion', 'requiredversion', 'version',
    'prefix', 'function', 'cmdlet', 'variable', 'alias', 'argumentlist',
    'scope', 'pssession', 'cimsession', 'cimresourceuri', 'cimnamespace',
    'assembly', 'moduleinfo'
)) {
    [void]$importModuleValueFlags.Add($flag)
}

$gciValueFlags = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
foreach ($flag in @('exclude', 'depth', 'attributes')) {
    [void]$gciValueFlags.Add($flag)
}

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

function Get-DecisionCount {
    param([System.Management.Automation.Language.Ast]$Root)
    $total = 0
    $nodes = $Root.FindAll({
        param($candidate)
        return (
            $candidate -is [System.Management.Automation.Language.IfStatementAst] -or
            $candidate -is [System.Management.Automation.Language.SwitchStatementAst] -or
            $candidate -is [System.Management.Automation.Language.ForStatementAst] -or
            $candidate -is [System.Management.Automation.Language.ForEachStatementAst] -or
            $candidate -is [System.Management.Automation.Language.WhileStatementAst] -or
            $candidate -is [System.Management.Automation.Language.DoWhileStatementAst] -or
            $candidate -is [System.Management.Automation.Language.DoUntilStatementAst] -or
            $candidate -is [System.Management.Automation.Language.CatchClauseAst] -or
            $candidate -is [System.Management.Automation.Language.TrapStatementAst] -or
            $candidate -is [System.Management.Automation.Language.PipelineChainAst] -or
            $candidate -is [System.Management.Automation.Language.TernaryExpressionAst] -or
            $candidate -is [System.Management.Automation.Language.BinaryExpressionAst] -or
            $candidate -is [System.Management.Automation.Language.AssignmentStatementAst]
        )
    }, $true)

    foreach ($node in $nodes) {
        if ([object]::ReferenceEquals($node, $Root)) {
            continue
        }
        if (Test-InsideNestedBoundary -Node $node -Root $Root) {
            continue
        }
        if ($node -is [System.Management.Automation.Language.IfStatementAst]) {
            $total += $node.Clauses.Count
        }
        elseif ($node -is [System.Management.Automation.Language.SwitchStatementAst]) {
            $total += $node.Clauses.Count
        }
        elseif ($node -is [System.Management.Automation.Language.BinaryExpressionAst]) {
            if (
                $node.Operator -eq [System.Management.Automation.Language.TokenKind]::And -or
                $node.Operator -eq [System.Management.Automation.Language.TokenKind]::Or -or
                $node.Operator -eq [System.Management.Automation.Language.TokenKind]::Xor -or
                $node.Operator -eq [System.Management.Automation.Language.TokenKind]::QuestionQuestion
            ) {
                $total += 1
            }
        }
        elseif ($node -is [System.Management.Automation.Language.AssignmentStatementAst]) {
            if ($node.Operator -eq [System.Management.Automation.Language.TokenKind]::QuestionQuestionEquals) {
                $total += 1
            }
        }
        else {
            $total += 1
        }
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

function Unwrap-SingleExpressionAst {
    param([System.Management.Automation.Language.Ast]$Node)
    $current = $Node
    while ($null -ne $current) {
        if ($current -is [System.Management.Automation.Language.ParenExpressionAst]) {
            $pipe = $current.Pipeline
            if ($pipe -is [System.Management.Automation.Language.PipelineAst] -and $pipe.PipelineElements.Count -eq 1) {
                $elem = $pipe.PipelineElements[0]
                if ($elem -is [System.Management.Automation.Language.CommandExpressionAst]) {
                    $current = $elem.Expression
                    continue
                }
                $current = $elem
                continue
            }
            break
        }
        if ($current -is [System.Management.Automation.Language.CommandExpressionAst]) {
            $current = $current.Expression
            continue
        }
        if ($current -is [System.Management.Automation.Language.PipelineAst] -and $current.PipelineElements.Count -eq 1) {
            $current = $current.PipelineElements[0]
            continue
        }
        break
    }
    return $current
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
        $val = $expr.Value
        if ([string]::IsNullOrEmpty($val)) {
            return $null
        }
        if (-not $AllowWildcard -and $val.Contains('*')) {
            return $null
        }
        if ($expr.StringConstantType -eq [System.Management.Automation.Language.StringConstantType]::BareWord) {
            if ((Test-RelativeOrPsFile $val) -or $val -eq '.' -or $val -eq '..') {
                return ConvertTo-NormalizedSlashes $val
            }
            return $null
        }
        return ConvertTo-NormalizedSlashes $val
    }
    if ($expr -is [System.Management.Automation.Language.ExpandableStringExpressionAst]) {
        $rawVal = $expr.Value
        $replaced = Resolve-PsScriptRootPrefix $rawVal
        if ($expr.NestedExpressions.Count -gt 0 -and $replaced -eq $rawVal) {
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
    if ($expr -is [System.Management.Automation.Language.BinaryExpressionAst] -and $expr.Operator -eq [System.Management.Automation.Language.TokenKind]::Plus) {
        $left = Resolve-PathAst -Node $expr.Left -AllowWildcard $AllowWildcard
        $right = Resolve-PathAst -Node $expr.Right -AllowWildcard $AllowWildcard
        if ($null -eq $left -or $null -eq $right) {
            return $null
        }
        return Merge-PathParts -Left $left -Right $right
    }
    if ($expr -is [System.Management.Automation.Language.CommandAst]) {
        $name = $expr.GetCommandName()
        if ($null -ne $name -and $name.Equals('Join-Path', [System.StringComparison]::OrdinalIgnoreCase)) {
            return Resolve-JoinPathAst -Command $expr -AllowWildcard $AllowWildcard
        }
        if ($null -ne $name -and $name.Equals('Split-Path', [System.StringComparison]::OrdinalIgnoreCase)) {
            return Resolve-SplitPathAst -Command $expr
        }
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

function Resolve-JoinPathAst {
    param(
        [System.Management.Automation.Language.CommandAst]$Command,
        [bool]$AllowWildcard = $false
    )
    $parts = [System.Collections.Generic.List[string]]::new()
    $elems = $Command.CommandElements
    for ($i = 1; $i -lt $elems.Count; $i++) {
        $elem = $elems[$i]
        if ($elem -is [System.Management.Automation.Language.CommandParameterAst]) {
            $pname = $elem.ParameterName
            if ($pname.Equals('Resolve', [System.StringComparison]::OrdinalIgnoreCase)) {
                continue
            }
            if (
                $pname.Equals('Path', [System.StringComparison]::OrdinalIgnoreCase) -or
                $pname.Equals('ChildPath', [System.StringComparison]::OrdinalIgnoreCase) -or
                $pname.Equals('AdditionalChildPath', [System.StringComparison]::OrdinalIgnoreCase)
            ) {
                $argNode = $elem.Argument
                if ($null -eq $argNode) {
                    $i++
                    if ($i -ge $elems.Count) {
                        return $null
                    }
                    $argNode = $elems[$i]
                }
                $seg = Resolve-JoinSegmentAst -Node $argNode -AllowWildcard $AllowWildcard
                if ($null -eq $seg) {
                    return $null
                }
                $parts.Add($seg)
                continue
            }
            return $null
        }
        $seg = Resolve-JoinSegmentAst -Node $elem -AllowWildcard $AllowWildcard
        if ($null -eq $seg) {
            return $null
        }
        $parts.Add($seg)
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

function Resolve-SplitPathAst {
    param([System.Management.Automation.Language.CommandAst]$Command)
    $sawParent = $false
    $target = $null
    $elems = $Command.CommandElements
    for ($i = 1; $i -lt $elems.Count; $i++) {
        $elem = $elems[$i]
        if ($elem -is [System.Management.Automation.Language.CommandParameterAst]) {
            $pname = $elem.ParameterName
            if ($pname.Equals('Parent', [System.StringComparison]::OrdinalIgnoreCase)) {
                $sawParent = $true
                continue
            }
            if ($pname.Equals('Path', [System.StringComparison]::OrdinalIgnoreCase)) {
                $argNode = $elem.Argument
                if ($null -eq $argNode) {
                    $i++
                    if ($i -lt $elems.Count) {
                        $argNode = $elems[$i]
                    }
                }
                if ($null -ne $argNode) {
                    $target = Resolve-PathAst -Node $argNode -AllowWildcard $false
                }
                continue
            }
            return $null
        }
        if ($null -eq $target) {
            $target = Resolve-PathAst -Node $elem -AllowWildcard $false
        }
    }
    if ($sawParent -and $target -eq '.') {
        return '..'
    }
    return $null
}

function Extract-ModuleNameFromHashtable {
    param([System.Management.Automation.Language.HashtableAst]$Table)
    foreach ($pair in $Table.KeyValuePairs) {
        $keyNode = $pair.Item1
        if ($keyNode -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
            if ($keyNode.Value.Equals('ModuleName', [System.StringComparison]::OrdinalIgnoreCase)) {
                $valExpr = Unwrap-SingleExpressionAst $pair.Item2
                if ($valExpr -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
                    return ConvertTo-NormalizedModuleSpecifier $valExpr.Value
                }
            }
        }
    }
    return $null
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
    if ($expr -is [System.Management.Automation.Language.ArrayLiteralAst]) {
        foreach ($item in $expr.Elements) {
            Add-ImportTargetsFromAst -Node $item -Imports $Imports
        }
        return
    }
    if ($expr -is [System.Management.Automation.Language.ArrayExpressionAst]) {
        foreach ($stmt in $expr.SubExpression.Statements) {
            Add-ImportTargetsFromAst -Node $stmt -Imports $Imports
        }
        return
    }
    if ($expr -is [System.Management.Automation.Language.HashtableAst]) {
        $modName = Extract-ModuleNameFromHashtable $expr
        if ($null -ne $modName) {
            [void]$Imports.Add($modName)
        }
        return
    }
    $resolvedPath = Resolve-PathAst -Node $expr -AllowWildcard $false
    if ($null -ne $resolvedPath) {
        $norm = ConvertTo-NormalizedModuleSpecifier $resolvedPath
        if ($null -ne $norm) {
            [void]$Imports.Add($norm)
        }
        return
    }
    if ($expr -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
        $norm = ConvertTo-NormalizedModuleSpecifier $expr.Value
        if ($null -ne $norm) {
            [void]$Imports.Add($norm)
        }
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

function Get-GciGlobSpecifier {
    param([System.Management.Automation.Language.CommandAst]$Command)
    $pathArg = $null
    $filterArg = $null
    $recurse = $false
    $elems = $Command.CommandElements
    for ($i = 1; $i -lt $elems.Count; $i++) {
        $elem = $elems[$i]
        if ($elem -is [System.Management.Automation.Language.CommandParameterAst]) {
            $pname = $elem.ParameterName
            if ($pname.Equals('Recurse', [System.StringComparison]::OrdinalIgnoreCase)) {
                $recurse = $true
                continue
            }
            if ($pname.Equals('Path', [System.StringComparison]::OrdinalIgnoreCase) -or $pname.Equals('LiteralPath', [System.StringComparison]::OrdinalIgnoreCase)) {
                $argNode = $elem.Argument
                if ($null -eq $argNode -and ($i + 1) -lt $elems.Count) {
                    $i++
                    $argNode = $elems[$i]
                }
                if ($null -ne $argNode) {
                    $extracted = Resolve-PathAst -Node $argNode -AllowWildcard $true
                    if ($null -ne $extracted) {
                        $pathArg = $extracted
                    }
                }
                continue
            }
            if ($pname.Equals('Filter', [System.StringComparison]::OrdinalIgnoreCase) -or $pname.Equals('Include', [System.StringComparison]::OrdinalIgnoreCase)) {
                $argNode = $elem.Argument
                if ($null -eq $argNode -and ($i + 1) -lt $elems.Count) {
                    $i++
                    $argNode = $elems[$i]
                }
                if ($null -ne $argNode) {
                    $extracted = Resolve-SimpleStringAst $argNode
                    if ($null -ne $extracted) {
                        $filterArg = $extracted
                    }
                }
                continue
            }
            if ($null -eq $elem.Argument -and ($gciValueFlags.Contains($pname) -or $commonValueFlags.Contains($pname))) {
                $i++
            }
            continue
        }
        if ($null -eq $pathArg) {
            $extracted = Resolve-PathAst -Node $elem -AllowWildcard $true
            if ($null -ne $extracted) {
                $pathArg = $extracted
            }
        }
    }
    if ($null -eq $pathArg) {
        return $null
    }
    $norm = ConvertTo-NormalizedSlashes $pathArg
    if (-not ($norm.StartsWith('./', [System.StringComparison]::Ordinal) -or $norm.StartsWith('../', [System.StringComparison]::Ordinal) -or $norm -eq '.')) {
        return $null
    }
    $dir = $null
    $pattern = $null
    $slashIdx = $norm.LastIndexOf('/')
    if ($slashIdx -ge 0 -and $norm.Substring($slashIdx + 1).Contains('*')) {
        $dir = $norm.Substring(0, $slashIdx)
        $pattern = $norm.Substring($slashIdx + 1)
    }
    else {
        if ($null -eq $filterArg) {
            return $null
        }
        $dir = $norm.TrimEnd('/')
        $pattern = $filterArg
    }
    $ext = $null
    if ($pattern.Equals('*.ps1', [System.StringComparison]::OrdinalIgnoreCase)) {
        $ext = '*.ps1'
    }
    elseif ($pattern.Equals('*.psm1', [System.StringComparison]::OrdinalIgnoreCase)) {
        $ext = '*.psm1'
    }
    else {
        return $null
    }
    $cleanDir = if ([string]::IsNullOrEmpty($dir)) { '.' } else { $dir }
    if ($recurse) {
        return 'glob:' + $cleanDir + '/**/' + $ext
    }
    return 'glob:' + $cleanDir + '/' + $ext
}

function Get-Imports {
    param([System.Management.Automation.Language.ScriptBlockAst]$Ast)
    $imports = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
    $gciGlobs = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
    $hasDynamicDotSource = $false

    if ($null -ne $Ast.ScriptRequirements -and $null -ne $Ast.ScriptRequirements.RequiredModules) {
        foreach ($mod in $Ast.ScriptRequirements.RequiredModules) {
            $norm = ConvertTo-NormalizedModuleSpecifier $mod.Name
            if ($null -ne $norm) {
                [void]$imports.Add($norm)
            }
        }
    }

    foreach ($usingStmt in $Ast.UsingStatements) {
        if (-not ($usingStmt -is [System.Management.Automation.Language.UsingStatementAst]) -or $usingStmt.UsingStatementKind -ne [System.Management.Automation.Language.UsingStatementKind]::Module) {
            continue
        }
        if ($null -ne $usingStmt.ModuleSpecification) {
            $modName = Extract-ModuleNameFromHashtable $usingStmt.ModuleSpecification
            if ($null -ne $modName) {
                [void]$imports.Add($modName)
            }
        }
        elseif ($null -ne $usingStmt.Name) {
            $norm = ConvertTo-NormalizedModuleSpecifier $usingStmt.Name.Value
            if ($null -ne $norm) {
                [void]$imports.Add($norm)
            }
        }
    }

    $commands = $Ast.FindAll({
        param($candidate)
        return $candidate -is [System.Management.Automation.Language.CommandAst]
    }, $true)

    foreach ($cmd in $commands) {
        if ($cmd.InvocationOperator -eq [System.Management.Automation.Language.TokenKind]::Dot -or $cmd.InvocationOperator -eq [System.Management.Automation.Language.TokenKind]::Ampersand) {
            if ($cmd.CommandElements.Count -gt 0) {
                $targetNode = $cmd.CommandElements[0]
                $targetPath = Resolve-PathAst -Node $targetNode -AllowWildcard $false
                if ($null -ne $targetPath) {
                    if ($cmd.InvocationOperator -eq [System.Management.Automation.Language.TokenKind]::Dot) {
                        if (Test-RelativeOrPsFile $targetPath) {
                            [void]$imports.Add((ConvertTo-RelativePrefix $targetPath))
                        }
                    }
                    elseif (Test-RelativePsScript $targetPath) {
                        [void]$imports.Add((ConvertTo-RelativePrefix $targetPath))
                    }
                }
                elseif ($cmd.InvocationOperator -eq [System.Management.Automation.Language.TokenKind]::Dot -and (Test-DynamicTargetAst $targetNode)) {
                    $hasDynamicDotSource = $true
                }
            }
            continue
        }

        $cmdName = $cmd.GetCommandName()
        if ([string]::IsNullOrEmpty($cmdName)) {
            continue
        }

        if ($cmdName.Equals('Import-Module', [System.StringComparison]::OrdinalIgnoreCase) -or $cmdName.Equals('ipmo', [System.StringComparison]::OrdinalIgnoreCase)) {
            $consumedPositional = $false
            $elems = $cmd.CommandElements
            for ($i = 1; $i -lt $elems.Count; $i++) {
                $elem = $elems[$i]
                if ($elem -is [System.Management.Automation.Language.CommandParameterAst]) {
                    $pname = $elem.ParameterName
                    if ($pname.Equals('Name', [System.StringComparison]::OrdinalIgnoreCase) -or $pname.Equals('FullyQualifiedName', [System.StringComparison]::OrdinalIgnoreCase)) {
                        $argNode = $elem.Argument
                        if ($null -eq $argNode -and ($i + 1) -lt $elems.Count) {
                            $i++
                            $argNode = $elems[$i]
                        }
                        if ($null -ne $argNode) {
                            Add-ImportTargetsFromAst -Node $argNode -Imports $imports
                        }
                        continue
                    }
                    if ($null -eq $elem.Argument -and ($importModuleValueFlags.Contains($pname) -or $commonValueFlags.Contains($pname))) {
                        $i++
                    }
                    continue
                }
                if (-not $consumedPositional) {
                    $consumedPositional = $true
                    Add-ImportTargetsFromAst -Node $elem -Imports $imports
                }
            }
            continue
        }

        if (
            $cmdName.Equals('Get-ChildItem', [System.StringComparison]::OrdinalIgnoreCase) -or
            $cmdName.Equals('gci', [System.StringComparison]::OrdinalIgnoreCase) -or
            $cmdName.Equals('dir', [System.StringComparison]::OrdinalIgnoreCase) -or
            $cmdName.Equals('ls', [System.StringComparison]::OrdinalIgnoreCase)
        ) {
            $glob = Get-GciGlobSpecifier $cmd
            if ($null -ne $glob) {
                [void]$gciGlobs.Add($glob)
            }
        }
    }

    if ($hasDynamicDotSource) {
        foreach ($glob in $gciGlobs) {
            [void]$imports.Add($glob)
        }
    }

    $sorted = [System.Collections.Generic.List[string]]::new($imports)
    $sorted.Sort([System.StringComparer]::Ordinal)
    return ,$sorted
}

function Get-Functions {
    param(
        [System.Management.Automation.Language.ScriptBlockAst]$Ast,
        [System.Management.Automation.Language.Token[]]$Tokens
    )
    $functions = [System.Collections.Generic.List[int[]]]::new()
    $excludedRanges = [System.Collections.Generic.List[int[]]]::new()

    $callables = $Ast.FindAll({
        param($candidate)
        return (
            $candidate -is [System.Management.Automation.Language.FunctionDefinitionAst] -or
            $candidate -is [System.Management.Automation.Language.ConfigurationDefinitionAst] -or
            $candidate -is [System.Management.Automation.Language.FunctionMemberAst]
        )
    }, $true)

    foreach ($callable in $callables) {
        $startLine = [int]$callable.Extent.StartLineNumber
        $endLine = [int]$callable.Extent.EndLineNumber
        $decisions = [int](Get-DecisionCount $callable.Body)
        $functions.Add([int[]]@($startLine, $endLine, $decisions))
    }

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

    $firstTopLine = 0
    $lastTopLine = 0
    foreach ($tok in $Tokens) {
        if (
            $tok.Kind -eq [System.Management.Automation.Language.TokenKind]::Comment -or
            $tok.Kind -eq [System.Management.Automation.Language.TokenKind]::NewLine -or
            $tok.Kind -eq [System.Management.Automation.Language.TokenKind]::LineContinuation -or
            $tok.Kind -eq [System.Management.Automation.Language.TokenKind]::EndOfInput
        ) {
            continue
        }
        $offset = [int]$tok.Extent.StartOffset
        $insideExcluded = $false
        foreach ($range in $excludedRanges) {
            if ($offset -ge $range[0] -and $offset -lt $range[1]) {
                $insideExcluded = $true
                break
            }
        }
        if ($insideExcluded) {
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

    if ($firstTopLine -gt 0) {
        if ($lastTopLine -lt $firstTopLine) {
            $lastTopLine = $firstTopLine
        }
        $scriptDecisions = [int](Get-DecisionCount $Ast)
        $functions.Add([int[]]@($firstTopLine, $lastTopLine, $scriptDecisions))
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
