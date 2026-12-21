# Optional per-user handler registration. Does not set the system default.
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'Cove.exe')).Path
$base = 'HKCU:\Software\Clients\StartMenuInternet\Cove'
$prog = 'HKCU:\Software\Classes\CoveBrowserURL'
$command = '"' + $exe + '" "%1"'
function Set-CoveRegistrationValue([string]$Path, [string]$Name, [string]$Value) {
    if (-not (Test-Path -LiteralPath $Path)) { New-Item -Path $Path -Force | Out-Null }
    if ($Name) {
        New-ItemProperty -LiteralPath $Path -Name $Name -Value $Value -PropertyType String -Force | Out-Null
    } else {
        Set-Item -LiteralPath $Path -Value $Value
    }
}
Set-CoveRegistrationValue $prog '' 'Cove web address'
Set-CoveRegistrationValue $prog 'URL Protocol' ''
Set-CoveRegistrationValue "$prog\shell\open\command" '' $command
Set-CoveRegistrationValue $base '' 'Cove'
Set-CoveRegistrationValue "$base\shell\open\command" '' ('"' + $exe + '"')
Set-CoveRegistrationValue "$base\Capabilities" 'ApplicationName' 'Cove'
Set-CoveRegistrationValue "$base\Capabilities" 'ApplicationDescription' 'Browse in Spaces without an account'
foreach ($scheme in 'http','https') {
    Set-CoveRegistrationValue "$base\Capabilities\URLAssociations" $scheme 'CoveBrowserURL'
}
Set-CoveRegistrationValue 'HKCU:\Software\RegisteredApplications' 'Cove' 'Software\Clients\StartMenuInternet\Cove\Capabilities'
Write-Output 'Registered Cove for this user. Choose it under Settings > Apps > Default apps.'
