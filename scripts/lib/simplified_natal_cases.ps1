# Cas de test natal simplifie - matrice input_precision x computed_scope (plan v2.4).

function Get-SimplifiedNatalParisLocation {
    return @{
        latitude  = 48.8566
        longitude = 2.3522
        label     = "Paris"
    }
}

function Get-SimplifiedNatalPositiveCases {
    $paris = Get-SimplifiedNatalParisLocation
    $contract = "astro_simplified_natal_request_v2"
    $excludedStable = @("ascendant", "houses", "sect", "house_placements")

    return @(
        [ordered]@{
            Label              = "date_only"
            Description        = "Date seule - fenetre ~50h, scope stable"
            Request            = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{ date = "1990-06-15" }
            }
            ExpectedInputPrecision = "date_only"
            ExpectedScope          = "stable_birth_date_profile"
            ExpectedLimitations    = @("birth_time_missing")
            ExpectedExcluded       = $excludedStable
            ExpectCounts           = $false
        },
        [ordered]@{
            Label              = "date_with_location_without_timezone"
            Description        = "Date + lieu sans timezone - scope stable, limitation lieu sans TZ"
            Request            = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{
                    date     = "1990-06-15"
                    location = $paris
                }
                input_metadata           = [ordered]@{ location_label = "Paris, France" }
            }
            ExpectedInputPrecision = "date_with_location_without_timezone"
            ExpectedScope          = "stable_birth_date_profile"
            ExpectedLimitations    = @("birth_time_missing", "location_provided_without_usable_timezone")
            ExpectedExcluded       = $excludedStable
            ExpectCounts           = $false
        },
        [ordered]@{
            Label              = "date_with_timezone_without_time"
            Description        = "Date + timezone sans heure - fenetre 24h locale"
            Request            = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{
                    date     = "1990-06-15"
                    timezone = "Europe/Paris"
                }
            }
            ExpectedInputPrecision = "date_with_timezone_without_time"
            ExpectedScope          = "stable_birth_date_profile"
            ExpectedLimitations    = @("birth_time_missing")
            ExpectedExcluded       = $excludedStable
            ExpectCounts           = $false
        },
        [ordered]@{
            Label              = "date_with_location_and_timezone_without_time"
            Description        = "Date + lieu + timezone sans heure - fenetre 24h locale"
            Request            = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{
                    date     = "1990-06-15"
                    timezone = "Europe/Paris"
                    location = $paris
                }
            }
            ExpectedInputPrecision = "date_with_location_and_timezone_without_time"
            ExpectedScope          = "stable_birth_date_profile"
            ExpectedLimitations    = @("birth_time_missing")
            ExpectedExcluded       = $excludedStable
            ExpectCounts           = $false
        },
        [ordered]@{
            Label              = "datetime_without_location"
            Description        = "Date + heure + timezone sans lieu - positions planetaires + aspects"
            Request            = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{
                    date     = "1990-06-15"
                    time     = "14:30:00"
                    timezone = "Europe/Paris"
                }
            }
            ExpectedInputPrecision = "datetime_without_location"
            ExpectedScope          = "planetary_positions"
            ExpectedLimitations    = @("location_missing_for_ascendant_and_houses")
            ExpectedExcluded       = $excludedStable
            ExpectCounts           = $true
            MinAspectCount         = 0
        },
        [ordered]@{
            Label              = "complete_birth_data"
            Description        = "Donnees completes - theme angular (ASC, maisons, aspects)"
            Request            = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{
                    date     = "1990-06-15"
                    time     = "14:30:00"
                    timezone = "Europe/Paris"
                    location = $paris
                }
            }
            ExpectedInputPrecision = "complete_birth_data"
            ExpectedScope          = "angular_chart"
            ExpectedLimitations    = @()
            ExpectedExcluded       = @()
            ExpectCounts           = $true
            MinPositionCount       = 1
            MinHouseCuspCount      = 1
            MinAspectCount         = 0
        },
        [ordered]@{
            Label              = "date_only_equinox_window"
            Description        = "Date equinoxe - verifie gestion faits ambigus / llm_controls moon.sign"
            Request            = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{ date = "1990-03-21" }
            }
            ExpectedInputPrecision = "date_only"
            ExpectedScope          = "stable_birth_date_profile"
            ExpectedLimitations    = @("birth_time_missing")
            ExpectedExcluded       = $excludedStable
            ExpectCounts           = $false
            AssertMoonAmbiguity    = $true
            AssertSunAmbiguity     = $true
            ExpectAmbiguousChapter = $true
        },
        [ordered]@{
            Label              = "bounded_approximate_window"
            Description        = "Fenêtre approximative de trois secondes"
            Request            = [ordered]@{
                request_contract_version = $contract
                birth = [ordered]@{ date = "2000-01-01"; time = "12:00:01"; timezone = "UTC" }
            }
            WindowSeconds      = 3
        }
    )
}

function Get-SimplifiedNatalNegativeCases {
    $contract = "astro_simplified_natal_request_v2"
    $paris = Get-SimplifiedNatalParisLocation

    return @(
        [ordered]@{
            Label                       = "invalid_date"
            Description                 = "Format date invalide"
            Request                     = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{ date = "not-a-date" }
            }
            ExpectedStatus              = 400
            ExpectedErrorCode           = "WINDOW_BAD_REQUEST"
        },
        [ordered]@{
            Label                       = "invalid_calendar_date"
            Description                 = "Date calendaire impossible"
            Request                     = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{ date = "2024-02-30" }
            }
            ExpectedStatus              = 400
            ExpectedErrorCode           = "WINDOW_BAD_REQUEST"
        },
        [ordered]@{
            Label                       = "time_without_timezone"
            Description                 = "Heure sans timezone, structure invalide"
            Request                     = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{
                    date = "1990-06-15"
                    time = "14:30:00"
                }
            }
            ExpectedStatus              = 400
            ExpectedErrorCode           = "INVALID_REQUEST_STRUCTURE"
        },
        [ordered]@{
            Label                       = "invalid_latitude"
            Description                 = "Latitude hors bornes"
            Request                     = [ordered]@{
                request_contract_version = $contract
                birth                    = [ordered]@{
                    date     = "1990-06-15"
                    location = @{ latitude = 91.0; longitude = 2.3522 }
                }
            }
            ExpectedStatus              = 422
            ExpectedErrorCode           = "WINDOW_INVALID_LOCATION"
        },
        [ordered]@{
            Label                       = "wrong_contract_version"
            Description                 = "Version du contrat inconnue"
            Request                     = [ordered]@{
                request_contract_version = "astro_simplified_natal_request_v0"
                birth                    = [ordered]@{ date = "1990-06-15" }
            }
            ExpectedStatus              = 400
            ExpectedErrorCode           = "INVALID_REQUEST_STRUCTURE"
        }
    )
}

function Get-SimplifiedNatalCaseByLabel {
    param([string]$Label)

    $all = @(Get-SimplifiedNatalPositiveCases) + @(Get-SimplifiedNatalNegativeCases)
    $match = $all | Where-Object { $_.Label -eq $Label }
    if (-not $match) {
        throw "Cas inconnu : $Label"
    }
    return $match
}

function Select-SimplifiedNatalCases {
    param(
        [string[]]$Labels = @(),
        [ValidateSet("positive", "negative", "all")]
        [string]$Kind = "all"
    )

    $cases = @()
    if ($Kind -in @("positive", "all")) {
        $cases += Get-SimplifiedNatalPositiveCases
    }
    if ($Kind -in @("negative", "all")) {
        $cases += Get-SimplifiedNatalNegativeCases
    }
    if ($Labels.Count -gt 0) {
        $cases = @($cases | Where-Object { $_.Label -in $Labels })
    }
    if ($cases.Count -eq 0) {
        throw "Aucun cas selectionne (Labels=$($Labels -join ','), Kind=$Kind)"
    }
    foreach ($case in $cases) {
        $version = if ($case.Request.request_contract_version -eq "astro_simplified_natal_request_v0") {
            "astro_simplified_natal_request_v0"
        } else { "astro_simplified_natal_request_v2" }
        $case.Request = New-AstralRecipeSimplifiedRequest -Birth $case.Request.birth -Version $version
        if ($case.WindowSeconds) {
            $case.Request.request.input.precision = @{
                precision = "approximate"; time = "12:00:01"; timezone = "UTC"
                interval = @{ start = "2000-01-01T12:00:00"; end = "2000-01-01T12:00:03" }
            }
        }
    }
    return $cases
}
