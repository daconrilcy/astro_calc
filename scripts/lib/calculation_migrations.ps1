function Invoke-CalculationMigrations {
    param(
        [Parameter(Mandatory = $true)][string]$RepoRoot,
        [string[]]$ComposeFiles = @("-f", "docker-compose.yml"),
        [string]$FromRevision = "",
        [switch]$VerifyOnly
    )

    $container = Get-AstralCalculationDatabaseTarget -RepoRoot $RepoRoot -ComposeFiles $ComposeFiles
    $script:AstralCalculationContainer = $container

    $importer = Join-Path $RepoRoot "scripts/import_json_db_to_postgres.py"
    $revision = & python $importer --print-revision
    if ($LASTEXITCODE -ne 0) { throw "Lecture de la révision SQL impossible." }

    $arguments = @($importer, "--container", $container.Trim(), "--database", $env:POSTGRES_DB,
        "--user", $env:POSTGRES_USER, "--expected-revision", $revision.Trim())
    if ($VerifyOnly) {
        & python @arguments --verify-only
        if ($LASTEXITCODE -ne 0) { throw "Référentiel du calculateur non conforme." }
        return
    }

    & python @arguments --verify-only 2>$null
    if ($LASTEXITCODE -eq 0) { return }

    & docker compose --project-directory $RepoRoot @ComposeFiles stop astral_gateway astral_llm_api
    if ($LASTEXITCODE -ne 0) { throw "Fermeture de l'admission impossible." }
    Wait-AstralCalculationJobsDrained -Container $container
    & docker compose --project-directory $RepoRoot @ComposeFiles stop astral_llm_worker astral_calculator_http
    if ($LASTEXITCODE -ne 0) { throw "Arrêt des lecteurs après drainage impossible." }
    if ($FromRevision) { $arguments += @("--from-revision", $FromRevision) }
    & python @arguments --admission-closed
    if ($LASTEXITCODE -ne 0) { throw "Migration du calculateur refusée ou échouée. Admission maintenue fermée." }
}
function Assert-AstralCalculationIdentifiers {
    foreach ($value in @($env:POSTGRES_USER, $env:POSTGRES_DB)) {
        if ($value -notmatch '^[A-Za-z0-9_][A-Za-z0-9_.-]*$') {
            throw "Identifiant PostgreSQL non pris en charge."
        }
    }
}

function Get-AstralCalculationDatabaseUri {
    foreach ($name in @("POSTGRES_USER", "POSTGRES_DB", "DATABASE_URL")) {
        if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($name))) {
            throw "$name est requis pour sélectionner la cible PostgreSQL."
        }
    }
    Assert-AstralCalculationIdentifiers
    $uri = $null
    if (-not [Uri]::TryCreate($env:DATABASE_URL, [UriKind]::Absolute, [ref]$uri) -or
        $uri.Scheme -notin @("postgres", "postgresql") -or $uri.Query -or $uri.Fragment -or
        [Uri]::UnescapeDataString($uri.AbsolutePath.TrimStart("/")) -cne $env:POSTGRES_DB -or
        [Uri]::UnescapeDataString($uri.UserInfo.Split(":")[0]) -cne $env:POSTGRES_USER) {
        throw "DATABASE_URL doit désigner explicitement la base et l'utilisateur Compose, sans paramètres."
    }
    return $uri
}

function Resolve-AstralCalculationPort {
    param([Uri]$Uri, $Bindings, [switch]$RequirePublished)
    $internal = $Uri.Host -eq "postgres" -and $Uri.Port -eq 5432
    if ($internal -and -not $RequirePublished) { return }
    $hosts = switch ($Uri.Host.Trim('[', ']')) {
        'localhost' { @('127.0.0.1', '::1') }
        '127.0.0.1' { @('127.0.0.1') }
        '::1' { @('::1') }
        default { @() }
    }
    foreach ($hostAddress in $hosts) {
        $allowed = if ($hostAddress -eq '127.0.0.1') { @('127.0.0.1', '0.0.0.0', '') } else { @('::1', '::') }
        foreach ($binding in @($Bindings)) {
            if ($binding -and [string]$binding.HostPort -eq [string]$Uri.Port -and $binding.HostIp -in $allowed) {
                return $hostAddress
            }
        }
    }
    throw "DATABASE_URL ne correspond pas au port PostgreSQL publié par ce Compose."
}

function Get-AstralCalculationComposeFiles {
    param([Parameter(Mandatory = $true)][string]$RepoRoot)
    $uri = Get-AstralCalculationDatabaseUri
    $main = Join-Path $RepoRoot "docker-compose.yml"
    $files = @("-f", $main)
    $containers = @(& docker compose --project-directory $RepoRoot @files ps --all -q postgres)
    if ($LASTEXITCODE -ne 0) { throw "Recherche du Compose PostgreSQL impossible." }
    if ($containers.Count -gt 1) { throw "Plusieurs conteneurs PostgreSQL Compose." }
    if ($containers.Count -eq 1 -and -not [string]::IsNullOrWhiteSpace($containers[0])) {
        $inspection = & docker inspect --format '{{json .}}' $containers[0].Trim()
        if ($LASTEXITCODE -ne 0) { throw "Inspection du Compose PostgreSQL impossible." }
        $info = $inspection | ConvertFrom-Json
        $labels = $info.Config.Labels
        if ($labels.'com.docker.compose.service' -ne "postgres" -or
            -not $labels.'com.docker.compose.project.config_files') {
            throw "Composition PostgreSQL active non identifiable."
        }
        $files = @()
        foreach ($file in $labels.'com.docker.compose.project.config_files'.Split(",")) {
            if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Fichier Compose actif introuvable : $file" }
            $files += @("-f", $file)
        }
        $bindings = if ($info.State.Running) { $info.NetworkSettings.Ports.'5432/tcp' } else { $info.HostConfig.PortBindings.'5432/tcp' }
        Resolve-AstralCalculationPort -Uri $uri -Bindings $bindings | Out-Null
    } elseif ($uri.Host -ne "postgres" -or $uri.Port -ne 5432) {
        $overlay = Join-Path $RepoRoot "docker-compose.dev-db-port.yml"
        if (-not (Test-Path -LiteralPath $overlay -PathType Leaf)) { throw "Publication PostgreSQL indisponible." }
        if ($uri.Host -notin @("localhost", "127.0.0.1", "[::1]", "::1")) { throw "Hôte PostgreSQL non pris en charge." }
        $files += @("-f", $overlay)
    }
    return $files
}

function Get-AstralCalculationDatabaseTarget {
    param(
        [Parameter(Mandatory = $true)][string]$RepoRoot,
        [string[]]$ComposeFiles = @("-f", "docker-compose.yml"),
        [switch]$RequirePublished
    )
    $uri = Get-AstralCalculationDatabaseUri
    $container = & docker compose --project-directory $RepoRoot @ComposeFiles ps -q postgres
    if ($LASTEXITCODE -ne 0 -or @($container).Count -ne 1 -or [string]::IsNullOrWhiteSpace($container)) {
        throw "Un seul conteneur PostgreSQL Compose doit être actif."
    }
    $inspection = & docker inspect --format '{{json .}}' $container.Trim()
    if ($LASTEXITCODE -ne 0) { throw "Inspection du conteneur PostgreSQL impossible." }
    $info = $inspection | ConvertFrom-Json
    if ($info.Config.Labels.'com.docker.compose.service' -ne "postgres" -or -not $info.Id) {
        throw "Le conteneur sélectionné n'est pas le service PostgreSQL Compose."
    }
    $bindings = @($info.NetworkSettings.Ports.'5432/tcp' | Where-Object { $_ })
    Resolve-AstralCalculationPort -Uri $uri -Bindings $bindings -RequirePublished:$RequirePublished | Out-Null
    $identity = Invoke-AstralContainerPsql -Container $info.Id -Sql "SELECT current_database() || '|' || current_user || '|' || current_schema()"
    if ($identity -cne "$($env:POSTGRES_DB)|$($env:POSTGRES_USER)|public") {
        throw "Identité de la base Compose inattendue."
    }
    return $info.Id
}

function Get-AstralCalculationPublishedUrl {
    param([string]$RepoRoot, [string[]]$ComposeFiles)
    $endpointExit = 0
    if ($env:DOCKER_CONTEXT) {
        $endpoint = & docker context inspect $env:DOCKER_CONTEXT --format '{{.Endpoints.docker.Host}}'
        $endpointExit = $LASTEXITCODE
    } elseif ($env:DOCKER_HOST) {
        $endpoint = $env:DOCKER_HOST
    } else {
        $endpoint = & docker context inspect --format '{{.Endpoints.docker.Host}}'
        $endpointExit = $LASTEXITCODE
    }
    if ($endpointExit -ne 0 -or $endpoint -notmatch '^(npipe:////\./pipe/[^/]+|unix:///.+)$') {
        throw "Les tests hôte exigent un daemon Docker local."
    }
    $container = Get-AstralCalculationDatabaseTarget -RepoRoot $RepoRoot -ComposeFiles $ComposeFiles -RequirePublished
    $inspection = & docker inspect --format '{{json .}}' $container
    if ($LASTEXITCODE -ne 0) { throw "Inspection du port PostgreSQL impossible." }
    $info = $inspection | ConvertFrom-Json
    $uri = Get-AstralCalculationDatabaseUri
    $address = Resolve-AstralCalculationPort -Uri $uri -Bindings $info.NetworkSettings.Ports.'5432/tcp' -RequirePublished
    if ($uri.Host -eq 'localhost') {
        $literal = if ($address -eq '::1') { '[::1]' } else { $address }
        $pattern = [regex]::new('(?i)(?<=@)localhost(?=:)')
        return $pattern.Replace($env:DATABASE_URL, $literal, 1)
    }
    return $env:DATABASE_URL
}

function Invoke-AstralCalculationDatabaseAction {
    param([Parameter(Mandatory = $true)][string]$Container,
          [Parameter(Mandatory = $true)][scriptblock]$Action)
    $previous = $env:ASTRAL_CALCULATION_SQL_CONTAINER
    try {
        $env:ASTRAL_CALCULATION_SQL_CONTAINER = $Container
        & $Action
    } finally {
        $env:ASTRAL_CALCULATION_SQL_CONTAINER = $previous
    }
}

function Invoke-AstralPinnedPsql {
    param([Parameter(Mandatory = $true)][string]$Sql)
    $container = $env:ASTRAL_CALCULATION_SQL_CONTAINER
    return Invoke-AstralContainerPsql -Container $container -Sql $Sql
}

function Invoke-AstralContainerPsql {
    param([string]$Container, [string]$Sql)
    Assert-AstralCalculationIdentifiers
    if ($Container -notmatch '^[a-f0-9]{64}$') {
        throw "Cible PostgreSQL épinglée invalide."
    }
    $output = & docker exec $Container env -i 'PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin' 'LC_ALL=C.UTF-8' psql -h /var/run/postgresql -p 5432 -X -v ON_ERROR_STOP=1 -t -A -U $env:POSTGRES_USER -d $env:POSTGRES_DB -c $Sql 2>&1
    if ($LASTEXITCODE -ne 0) { throw ($output | Out-String) }
    return ($output | Out-String).Trim()
}

function Wait-AstralCalculationJobsDrained {
    param([Parameter(Mandatory = $true)][string]$Container, [int]$TimeoutSeconds = 120)
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    $exists = Invoke-AstralContainerPsql -Container $Container -Sql "SELECT to_regclass('public.llm_jobs') IS NOT NULL"
    if ($exists.Trim() -eq "f") { return }
    if ($exists.Trim() -ne "t") { throw "État des jobs indéterminé." }
    do {
        $active = Invoke-AstralContainerPsql -Container $Container -Sql "SELECT count(*) FROM public.llm_jobs WHERE status IN ('queued', 'running')"
        if ($active.Trim() -notmatch '^[0-9]+$') { throw "Drainage des jobs invérifiable." }
        if ([long]$active.Trim() -eq 0) { return }
        Start-Sleep -Seconds 2
    } while ((Get-Date) -lt $deadline)
    throw "Jobs encore en attente ou en cours. Admission fermée, worker conservé pour drainage."
}

function Get-AstralCalculationIdHighWater {
    param([Parameter(Mandatory = $true)][string]$Container,
          [Parameter(Mandatory = $true)][string]$Database,
          [Parameter(Mandatory = $true)][string]$RepoRoot)
    if ($Container -notmatch '^[a-f0-9]{64}$' -or $Database -notmatch '^[A-Za-z0-9_][A-Za-z0-9_.-]*$') {
        throw "Cible de réservation invalide."
    }
    $arguments = @((Join-Path $RepoRoot "scripts/import_json_db_to_postgres.py"),
        "--container", $Container, "--database", $Database, "--user", $env:POSTGRES_USER,
        "--read-chart-id-high-water", "--admission-closed")
    $value = & python @arguments
    if ($LASTEXITCODE -ne 0 -or $value -notmatch '^[0-9]+$' -or [long]$value -ge 2147483647) {
        throw "Borne de réservation non vérifiable ou épuisée."
    }
    return [long]$value
}

function Invoke-AstralCalculationIdReservation {
    param([Parameter(Mandatory = $true)][string]$RetiredContainer,
          [Parameter(Mandatory = $true)][string]$RetiredDatabase,
          [Parameter(Mandatory = $true)][string]$RestoredContainer,
          [Parameter(Mandatory = $true)][string]$RestoredDatabase,
          [Parameter(Mandatory = $true)][string]$RepoRoot)
    $retired = Get-AstralCalculationIdHighWater -Container $RetiredContainer -Database $RetiredDatabase -RepoRoot $RepoRoot
    $restored = Get-AstralCalculationIdHighWater -Container $RestoredContainer -Database $RestoredDatabase -RepoRoot $RepoRoot
    $highWater = [Math]::Max($retired, $restored)
    $arguments = @((Join-Path $RepoRoot "scripts/import_json_db_to_postgres.py"),
        "--container", $RestoredContainer, "--database", $RestoredDatabase, "--user", $env:POSTGRES_USER,
        "--reserve-chart-ids", $highWater, "--admission-closed")
    & python @arguments
    if ($LASTEXITCODE -ne 0) { throw "Réservation impossible, admission maintenue fermée." }
}
