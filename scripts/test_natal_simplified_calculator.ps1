<#
.SYNOPSIS
    Tests HTTP reels — POST /v1/internal/calculations/natal/simplified (tous les cas positifs + negatifs).

.DESCRIPTION
    Valide la matrice input_precision / computed_scope, llm_payload, limitations et erreurs 422 (calculateur seul).
    Necessite calculateur demarre, PostgreSQL pret, ephemerides SWE.

.EXAMPLE
    .\scripts\test_natal_simplified_calculator.ps1

.EXAMPLE
    .\scripts\test_natal_simplified_calculator.ps1 -Case date_only,complete_birth_data

.EXAMPLE
    .\scripts\test_natal_simplified_calculator.ps1 -NegativeOnly
#>
param(
    [string]$CalculatorBase = "",
    [string[]]$Case = @(),
    [switch]$PositiveOnly,
    [switch]$NegativeOnly,
    [switch]$SaveOutputs,
    [switch]$Bootstrap,
    [switch]$RequireWindowProgress,
    [string]$OutputDir = "",
    [int]$WaitReadySec = 120,
    [int]$TimeoutSec = 120
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot "lib\astral_http_auth.ps1")
. (Join-Path $PSScriptRoot "lib\simplified_natal_cases.ps1")
. (Join-Path $PSScriptRoot "lib\simplified_natal_assertions.ps1")
Import-AstralDotEnv -RepoRoot $repoRoot

$CalculatorBase = Resolve-AstralCalculatorBaseForHost -CalculatorBase $CalculatorBase

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $repoRoot "output\natal_simplified\calculator"
}
if ($SaveOutputs) {
    New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
}

$kind = "all"
if ($PositiveOnly) { $kind = "positive" }
if ($NegativeOnly) { $kind = "negative" }
$cases = @(Select-SimplifiedNatalCases -Labels $Case -Kind $kind)
if ($RequireWindowProgress -and ($Case.Count -ne 1 -or $Case[0] -ne "bounded_approximate_window")) {
    throw "La vérification de reprise exige -Case bounded_approximate_window."
}

Write-SimplifiedTestBanner -Title "Test calculateur natal simplifie" -CalculatorBase $CalculatorBase

if ($Bootstrap) { throw "La recette ne modifie ni ne vérifie les migrations. Préparez la cible séparément." }

$headers = New-AstralAuthHeaders -Service calculator
Write-Host "Attente readiness calculateur..."
Test-AstralServiceReady -BaseUrl $CalculatorBase -Headers $headers -TimeoutSec $WaitReadySec | Out-Null

$catalogIssue = Test-SimplifiedCatalogReady -CalculatorBase $CalculatorBase -Headers $headers
if ($catalogIssue) {
    Write-Host $catalogIssue -ForegroundColor Red
    exit 1
}

$passed = 0
$failed = 0
$failuresAll = [System.Collections.Generic.List[string]]::new()

foreach ($testCase in $cases) {
    $uri = "$($CalculatorBase.TrimEnd('/'))/v1/internal/calculations/natal/simplified"
    $result = Invoke-AstralCalculationWindow -Uri $uri -Headers $headers -Body $testCase.Request -TimeoutSec $TimeoutSec
    if ($RequireWindowProgress -and $testCase.WindowSeconds -and $result.ProgressBlocks -lt 1) {
        throw "La recette de reprise exige une taille de bloc inférieure à la fenêtre de trois secondes."
    }

    if ($testCase.ExpectedStatus) {
        if ($SaveOutputs) {
            $outPath = Join-Path $OutputDir "$($testCase.Label).json"
            $payload = if ($null -ne $result.Body) { $result.Body } else { [ordered]@{ status_code = $result.StatusCode; raw = $result.Raw } }
            $payload | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $outPath -Encoding utf8
        }
        $actualCode = Get-AstralRecipeFailureCode $result.Body
        $ok = ($result.StatusCode -eq $testCase.ExpectedStatus -and $actualCode -eq $testCase.ExpectedErrorCode)
        if (-not $ok) {
            $failed++
            $msg = "HTTP=$($result.StatusCode) code=$actualCode attendus=$($testCase.ExpectedStatus)/$($testCase.ExpectedErrorCode)"
            $failuresAll.Add("$($testCase.Label): $msg")
            Write-SimplifiedCaseResult -Label "$($testCase.Label) ($($testCase.Description))" -Passed $false -Failures @($msg)
        } else {
            $passed++
            Write-SimplifiedCaseResult -Label "$($testCase.Label) ($($testCase.Description))" -Passed $true
        }
        continue
    }

    if (-not $result.Ok) {
        $failed++
        $msg = "HTTP $($result.StatusCode)"
        $msg += " - code=$(Get-AstralRecipeFailureCode $result.Body)"
        $failuresAll.Add("$($testCase.Label): $msg")
        Write-SimplifiedCaseResult -Label "$($testCase.Label)" -Passed $false -Failures @($msg)
        continue
    }

    if ($SaveOutputs) {
        $outPath = Join-Path $OutputDir "$($testCase.Label).json"
        $result.Body | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $outPath -Encoding utf8
    }

    $caseFailures = Assert-SimplifiedCalculatorResponse -Response $result.Body -Case $testCase
    if ($caseFailures.Count -eq 0) {
        $passed++
        $detail = if ($result.Body.status -eq "complete") {
            "window_seconds=$($result.Body.result.facts.observed_seconds) blocks=$($result.ProgressBlocks)"
        } else {
            "scope=$($result.Body.computed_scope) facts=$($result.Body.sign_facts.Count) ambiguous=$($result.Body.ambiguous_facts.Count)"
        }
        Write-SimplifiedCaseResult -Label "$($testCase.Label) - $detail" -Passed $true
    } else {
        $failed++
        foreach ($f in $caseFailures) { $failuresAll.Add("$($testCase.Label): $f") }
        Write-SimplifiedCaseResult -Label "$($testCase.Label)" -Passed $false -Failures $caseFailures
    }
}

Write-Host ""
Write-Host "Resultat : $passed OK, $failed FAIL sur $($cases.Count) cas" -ForegroundColor $(if ($failed -eq 0) { "Green" } else { "Red" })
if ($failed -gt 0) {
    exit 1
}

Write-Host "Calculator simplified OK." -ForegroundColor Green
