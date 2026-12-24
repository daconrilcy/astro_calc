param(
    [Parameter(Mandatory = $true)][string]$GeneratedPayloadPath
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$goldenPath = Join-Path $repoRoot "tests\golden\natal_payload_v13_paris_1990.json"
$workDir = Join-Path $repoRoot "target\natal_v13_golden_diff"
$utf8NoBom = New-Object System.Text.UTF8Encoding $false

function Read-JsonFile($path) {
    Get-Content -Raw -LiteralPath $path | ConvertFrom-Json
}

function Contract-Projection($payload) {
    [ordered]@{
        product_code = $payload.product_code
        reference_version_id = $payload.reference_version_id
        birth_datetime_utc = $payload.birth_datetime_utc
        angles = $payload.angles
        dignities = $payload.dignities
        chart_emphasis = $payload.chart_emphasis
        rulership_context = $payload.rulership_context
        house_axis_emphasis = $payload.house_axis_emphasis
        lunar_phase_context = $payload.lunar_phase_context
        accidental_dignities = $payload.accidental_dignities
        # Ordre des signaux actifs non contractuel ; tri pour diff stable.
        signal_keys = @(
            $payload.signals | ForEach-Object { $_.signal_key } | Sort-Object
        )
        reading_plan = $payload.reading_plan
    }
}

function Projection-Json($payload) {
    Contract-Projection $payload | ConvertTo-Json -Depth 100 -Compress
}

# Comparaison historique d'un contenu fourni explicitement.
$generated = Read-JsonFile $GeneratedPayloadPath
$golden = Read-JsonFile $goldenPath
$generatedProjection = Projection-Json $generated
$goldenProjection = Projection-Json $golden

if ($generatedProjection -ne $goldenProjection) {
    $generatedOut = Join-Path $workDir "generated_projection.json"
    $goldenOut = Join-Path $workDir "golden_projection.json"
    [System.IO.File]::WriteAllText($generatedOut, $generatedProjection, $utf8NoBom)
    [System.IO.File]::WriteAllText($goldenOut, $goldenProjection, $utf8NoBom)
    throw "Generated natal v13 projection differs from golden. See $generatedOut and $goldenOut."
}

Write-Host "Generated natal v13 projection matches golden."
