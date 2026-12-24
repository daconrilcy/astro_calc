param(
    [string]$CalculatorUrl = "http://127.0.0.1:8080",
    [int]$ReadyTimeoutSec = 90
)

$ErrorActionPreference = "Stop"
. "$PSScriptRoot/lib/real_e2e_common.ps1"
$repoRoot = Initialize-E2E
$headers = New-AstralAuthHeaders -Service calculator
Wait-E2EReady -BaseUrl $CalculatorUrl -ServiceName calculator -TimeoutSec $ReadyTimeoutSec
foreach ($schema in @("astro_engine_request_v2", "astro_engine_response_v2", "astro_simplified_natal_request_v2", "astro_simplified_natal_response_v2", "calculation_progress_v1")) {
    $response = Invoke-RestMethod -Uri "$CalculatorUrl/v1/schemas/$schema" -Headers $headers
    if (-not $response.title -and -not $response.'$schema') { throw "Schéma absent : $schema." }
}
$full = Get-E2EJsonFile -Path (Join-Path $repoRoot "contracts/integration/examples/natal_calculation_request_v2.paris_1990.json")
$full.projection_level = "compact"
foreach ($case in @(
    @{ path = "natal"; body = $full; version = "astro_engine_response_v2" },
    @{ path = "natal/simplified"; body = (New-AstralRecipeSimplifiedRequest -Birth @{ date = "1990-06-15"; time = "14:30:00"; timezone = "Europe/Paris"; location = @{ latitude = 48.8566; longitude = 2.3522 } }); version = "astro_simplified_natal_response_v2" }
)) {
    $result = Invoke-AstralCalculationWindow -Uri "$CalculatorUrl/v1/internal/calculations/$($case.path)" -Headers $headers -Body $case.body
    if (-not $result.Ok -or $result.Body.response_contract_version -ne $case.version) {
        throw "Contrat de calcul inattendu pour $($case.path)."
    }
}
Write-Host "Recette calculateur v2 réussie."
