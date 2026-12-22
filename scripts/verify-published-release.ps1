param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')]
    [string]$Repository,
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^v?[0-9A-Za-z][0-9A-Za-z.+-]*$')]
    [string]$Tag,
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z0-9_.-]+\.txt$')]
    [string]$ChecksumAsset
)

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
function Get-ReleaseAsset([string]$Url, [string]$Destination) {
    for ($attempt = 1; $attempt -le 3; $attempt++) {
        try {
            Invoke-WebRequest -Uri $Url -OutFile $Destination -UseBasicParsing
            return
        } catch {
            if ($attempt -eq 3) { throw }
            Start-Sleep -Seconds $attempt
        }
    }
}
$projectRoot = Split-Path -Parent $PSScriptRoot
$configPath = Join-Path $projectRoot 'src-tauri\tauri.conf.json'
$version = $Tag -replace '^v', ''
$installerName = "Lumo-Hub_${version}_x64-setup.exe"
$baseUrl = "https://github.com/$Repository/releases/download/$([uri]::EscapeDataString($Tag))"
$expectedUrl = "$baseUrl/$([uri]::EscapeDataString($installerName))"
$tempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("lumo-release-check-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tempDir | Out-Null
try {
    $manifestPath = Join-Path $tempDir 'latest.json'
    $installerPath = Join-Path $tempDir $installerName
    $signaturePath = "$installerPath.sig"
    Get-ReleaseAsset "$baseUrl/latest.json" $manifestPath
    $manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($manifest.version -cne $version -or $manifest.platforms.'windows-x86_64'.url -cne $expectedUrl) {
        throw '线上清单中的版本或安装包地址不匹配。'
    }
    Get-ReleaseAsset "$expectedUrl.sig" $signaturePath
    $signature = [System.IO.File]::ReadAllText($signaturePath).Trim()
    if ($manifest.platforms.'windows-x86_64'.signature -cne $signature) {
        throw '线上清单签名与签名文件不一致。'
    }
    Get-ReleaseAsset $expectedUrl $installerPath
    & cargo run --quiet --manifest-path (Join-Path $projectRoot 'src-tauri\Cargo.toml') --example verify-update -- $configPath $installerPath $signaturePath
    if ($LASTEXITCODE -ne 0) { throw '线上安装包签名验证失败。' }
    $sumsPath = Join-Path $tempDir 'SHA256SUMS.txt'
    Get-ReleaseAsset "$baseUrl/$([uri]::EscapeDataString($ChecksumAsset))" $sumsPath
    $sums = [System.IO.File]::ReadAllLines($sumsPath)
    foreach ($path in @($manifestPath, $installerPath, $signaturePath)) {
        $name = [System.IO.Path]::GetFileName($path)
        $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        if (-not ($sums | Where-Object { $_ -ceq "$hash *$name" -or $_ -ceq "$hash  $name" })) {
            throw "线上 SHA256 校验不匹配：$name"
        }
    }
    Write-Output "线上更新资产验证通过：$Tag"
} finally {
    foreach ($name in @('latest.json', $installerName, "$installerName.sig", 'SHA256SUMS.txt')) {
        $path = Join-Path $tempDir $name
        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path -Force }
    }
    Remove-Item -LiteralPath $tempDir -Force
}
