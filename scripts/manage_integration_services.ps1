<#
.SYNOPSIS
    Vérifie et consulte le catalogue de services installé par les migrations.
.EXAMPLE
    .\scripts\manage_integration_services.ps1 -Verify
.EXAMPLE
    .\scripts\manage_integration_services.ps1 -Get -ServiceCode natal_basic
#>
param(
    [switch]$Verify,
    [switch]$List,
    [switch]$Get,
    [string]$ServiceCode = ""
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot "lib/astral_http_auth.ps1")
. (Join-Path $PSScriptRoot "lib/calculation_migrations.ps1")
Import-AstralDotEnv -RepoRoot $repoRoot

if (@($Verify, $List, $Get | Where-Object { $_ }).Count -ne 1) {
    throw "Choisir une seule opération parmi -Verify, -List et -Get."
}
if ($Get -and $ServiceCode -notmatch '^[a-z0-9_]+$') {
    throw "-Get requiert un code de service valide."
}
$composeFiles = Get-AstralCalculationComposeFiles -RepoRoot $repoRoot
$container = Get-AstralCalculationDatabaseTarget -RepoRoot $repoRoot -ComposeFiles $composeFiles
if ($Verify) {
    Invoke-CalculationMigrations -RepoRoot $repoRoot -ComposeFiles $composeFiles -VerifyOnly
    Write-Output "Catalogue canonique vérifié."
    return
}
$sql = if ($List) {
    "SELECT service_code, profile_code, availability, calculation_mode, sort_order FROM public.llm_integration_services ORDER BY sort_order, service_code"
} else {
    "SELECT row_to_json(t) FROM public.llm_integration_services t WHERE service_code = '$ServiceCode'"
}
$result = Invoke-AstralContainerPsql -Container $container -Sql $sql
if ($Get -and [string]::IsNullOrWhiteSpace($result)) { throw "Service introuvable : $ServiceCode" }
Write-Output $result
