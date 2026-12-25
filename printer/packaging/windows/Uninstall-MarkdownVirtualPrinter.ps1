param()

$ErrorActionPreference = 'Stop'
$packageName = 'AoJeferson.MarkdownVirtualPrinter'
$stateDirectory = Join-Path $env:LOCALAPPDATA 'MarkdownVirtualPrinter'
$ownedCertificatePath = Join-Path $stateDirectory 'installer-owned-certificate.txt'
$installed = @(Get-AppxPackage -Name $packageName)
foreach ($package in $installed) {
    Remove-AppxPackage -Package $package.PackageFullName -ErrorAction Stop
}

# Remove only trust entries recorded as added by this installer.
if (Test-Path -LiteralPath $ownedCertificatePath -PathType Leaf) {
    $ownedThumbprints = @(Get-Content -LiteralPath $ownedCertificatePath | Where-Object { $_ })
    $store = New-Object System.Security.Cryptography.X509Certificates.X509Store('TrustedPeople', 'CurrentUser')
    $store.Open([System.Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite)
    try {
        $stillInstalled = @(Get-AppxPackage -Name $packageName).Count -gt 0
        if (-not $stillInstalled) {
            foreach ($thumbprint in $ownedThumbprints) {
                $trusted = $store.Certificates | Where-Object { $_.Thumbprint -eq $thumbprint } | Select-Object -First 1
                if ($trusted) {
                    $store.Remove($trusted)
                }
            }
        }
    } finally {
        $store.Close()
    }
    if (-not $stillInstalled) {
        Remove-Item -LiteralPath $ownedCertificatePath -Force
        if ((Get-ChildItem -LiteralPath $stateDirectory -Force | Measure-Object).Count -eq 0) {
            Remove-Item -LiteralPath $stateDirectory -Force
        }
    }
}

Write-Host 'Removed Markdown Virtual Printer from the current Windows user. No administrator credentials were requested.'
