<#
.SYNOPSIS
    Lance la suite complete de validation des services horoscope period.
#>
param(
    [string]$BaseUrl = "http://127.0.0.1:8081",
    [switch]$SkipRustChecks,
    [switch]$SkipFakeSmoke,
    [switch]$SkipFreeNext7FakeSmoke,
    [switch]$RunRealE2E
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

if (-not $SkipFakeSmoke) {
    if (-not $SkipFreeNext7FakeSmoke) {
    Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_free_next_7_days_natal" -Headers $headers -Fake | Out-Null
    }
    Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_basic_next_7_days_natal" -Headers $headers -Fake | Out-Null
    Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_premium_next_7_days_natal" -Headers $headers -Fake | Out-Null
}
if ($RunRealE2E) {
    Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_free_next_7_days_natal" -Headers $headers | Out-Null
    Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_basic_next_7_days_natal" -Headers $headers | Out-Null
    Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_premium_next_7_days_natal" -Headers $headers | Out-Null
}
