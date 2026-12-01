param(
    [string]$PackagePath,
    [string]$CertificatePath
)

$ErrorActionPreference = 'Stop'

function Resolve-ReleaseFile([string]$Path, [string]$Pattern, [string]$Description) {
    if (-not [string]::IsNullOrWhiteSpace($Path)) {
        $resolved = Resolve-Path -LiteralPath $Path -ErrorAction Stop
        return $resolved.Path
    }

    $matches = @(Get-ChildItem -LiteralPath $PSScriptRoot -File -Filter $Pattern)
    if ($matches.Count -ne 1) {
        throw "Expected exactly one $Description in '$PSScriptRoot'; found $($matches.Count). Pass its path explicitly if it is elsewhere."
    }
    return $matches[0].FullName
}

$package = Resolve-ReleaseFile $PackagePath '*.msix' 'MSIX package'
$certificateFile = Resolve-ReleaseFile $CertificatePath '*.cer' 'public signing certificate'
$manifestPath = Join-Path $PSScriptRoot 'AppxManifest.xml'
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw "AppxManifest.xml was not found beside this installer. Extract the complete release ZIP before installing."
}

[xml]$manifest = Get-Content -LiteralPath $manifestPath -Raw
$publisher = [string]$manifest.Package.Identity.Publisher
if ([string]::IsNullOrWhiteSpace($publisher)) {
    throw 'The release manifest does not declare a package publisher.'
}

$certificate = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($certificateFile)
if ($certificate.HasPrivateKey) {
    throw 'The release must contain only the public .cer certificate, never a private signing key.'
}
if ($certificate.Subject -ne $publisher) {
    throw "Certificate subject '$($certificate.Subject)' does not match package publisher '$publisher'."
}
$now = [DateTime]::UtcNow
if ($now -lt $certificate.NotBefore.ToUniversalTime() -or $now -gt $certificate.NotAfter.ToUniversalTime()) {
    throw 'The package signing certificate is outside its validity period.'
}

# Import only into the current user's trust store. This does not change the
# machine trust store and does not require elevation. Add-AppxPackage registers
# the MSIX for the current user only.
$stateDirectory = Join-Path $env:LOCALAPPDATA 'MarkdownVirtualPrinter'
$ownedCertificatePath = Join-Path $stateDirectory 'installer-owned-certificate.txt'
$store = New-Object System.Security.Cryptography.X509Certificates.X509Store('TrustedPeople', 'CurrentUser')
$store.Open([System.Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite)
$alreadyTrusted = $false
try {
    $alreadyTrusted = @($store.Certificates | Where-Object { $_.Thumbprint -eq $certificate.Thumbprint }).Count -gt 0
    if (-not $alreadyTrusted) {
        $store.Add($certificate)
    }
} finally {
    $store.Close()
}

try {
    if (-not $alreadyTrusted) {
        New-Item -ItemType Directory -Path $stateDirectory -Force | Out-Null
        $ownedThumbprints = @()
        if (Test-Path -LiteralPath $ownedCertificatePath -PathType Leaf) {
            $ownedThumbprints = @(Get-Content -LiteralPath $ownedCertificatePath | Where-Object { $_ })
        }
        if ($ownedThumbprints -notcontains $certificate.Thumbprint) {
            Add-Content -LiteralPath $ownedCertificatePath -Value $certificate.Thumbprint -Encoding ascii
        }
    }
    Add-AppxPackage -Path $package -ErrorAction Stop
} catch {
    if (-not $alreadyTrusted) {
        $cleanup = New-Object System.Security.Cryptography.X509Certificates.X509Store('TrustedPeople', 'CurrentUser')
        $cleanup.Open([System.Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite)
        try {
            $cleanup.Remove($certificate)
        } finally {
            $cleanup.Close()
        }
        if (Test-Path -LiteralPath $ownedCertificatePath -PathType Leaf) {
            $remainingThumbprints = @(Get-Content -LiteralPath $ownedCertificatePath | Where-Object { $_ -and $_ -ne $certificate.Thumbprint })
            if ($remainingThumbprints.Count -gt 0) {
                Set-Content -LiteralPath $ownedCertificatePath -Value $remainingThumbprints -Encoding ascii
            } else {
                Remove-Item -LiteralPath $ownedCertificatePath -Force -ErrorAction SilentlyContinue
            }
        }
    }
    throw
}

Write-Host 'Installed Markdown Virtual Printer for the current Windows user. No administrator credentials were requested.'
