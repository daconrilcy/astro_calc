<#
.SYNOPSIS
    Lance un E2E HTTP reel pour le service horoscope_free_daily.

.DESCRIPTION
    Ce script utilise les services locaux Docker : calcul natal via le calculateur,
    soumission asynchrone via POST /v1/jobs, polling du statut, validations de la
    forme publique Free, puis ecriture des sorties JSON et Markdown.

.EXAMPLE
    .\scripts\test_horoscope_free_daily_real_e2e.ps1

.EXAMPLE
    .\scripts\test_horoscope_free_daily_real_e2e.ps1 -Date 2026-06-07 -OutputDir output\horoscope_free_daily_real
#>
param(
    [string]$LlmUrl = "http://127.0.0.1:8081",
    [string]$Date = "2026-06-06",
    [string]$Timezone = "Europe/Paris",
    [string]$TargetLanguage = "fr",
    [string]$AudienceLevel = "beginner",
    [int]$PollTimeoutSec = 300,
    [int]$PollIntervalSec = 5,
    [string]$OutputDir = "",
    [string]$IdempotencyKey = ""
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib/astral_http_auth.ps1")
Import-AstralDotEnv -RepoRoot (Split-Path -Parent $PSScriptRoot)
$headers = New-AstralAuthHeaders -Service llm
$status = Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_free_daily" -Headers $headers -Date $Date -Timezone $Timezone -Language $TargetLanguage -Audience $AudienceLevel -IdempotencyKey $IdempotencyKey -TimeoutSec $PollTimeoutSec -PollSeconds $PollIntervalSec -OutputDir $OutputDir
$status | ConvertTo-Json -Depth 80
