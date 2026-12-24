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
$status = Invoke-AstralHoroscopeRecipe -BaseUrl $LlmUrl -ServiceCode "horoscope_basic_daily_natal_3_slots" -Headers $headers -Date $Date -Timezone $Timezone -Language $TargetLanguage -Audience $AudienceLevel -IdempotencyKey $IdempotencyKey -TimeoutSec $PollTimeoutSec -PollSeconds $PollIntervalSec -OutputDir $OutputDir
$reading = $status.result.reading
Write-Host $reading.summary.title
Write-Host $reading.summary.text
foreach ($slot in @($reading.slots)) {
    Write-Host "$($slot.slot_label)  $($slot.theme)"
    Write-Host $slot.text
    Write-Host $slot.advice
}
