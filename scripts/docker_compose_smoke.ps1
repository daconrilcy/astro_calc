<#

.SYNOPSIS

    Smoke E2E HTTP recommande : full natal via jobs async (fake).

#>

param(

    [string]$LlmUrl = "http://localhost:8081"

)



$ErrorActionPreference = "Stop"

& (Join-Path $PSScriptRoot "test_natal_from_birth_e2e.ps1") -LlmBase $LlmUrl
