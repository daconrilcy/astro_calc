<#
.SYNOPSIS
    Lance la suite complete de validation du service horoscope_free_daily.

.EXAMPLE
    .\scripts\test_horoscope_free_daily_all.ps1

.EXAMPLE
    .\scripts\test_horoscope_free_daily_all.ps1 -BaseUrl http://127.0.0.1:8081
#>
param(
    [string]$BaseUrl = "http://127.0.0.1:8081",
    [switch]$SkipRustChecks,
    [switch]$SkipSmoke
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib/astral_http_auth.ps1")
Import-AstralDotEnv -RepoRoot (Split-Path -Parent $PSScriptRoot)
$headers = New-AstralAuthHeaders -Service llm

if (-not $SkipRustChecks) {
    foreach ($test in @("integration_services_tests", "integration_jobs_tests", "contracts_publish_tests")) {
        & cargo test -p astral_llm_api --test $test
        if ($LASTEXITCODE -ne 0) { throw "Échec cargo : $test" }
    }
}

if (-not $SkipSmoke) {
    Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_basic_daily_natal_3_slots" -Headers $headers -Fake | Out-Null
    Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_free_daily" -Headers $headers -Fake | Out-Null
}
