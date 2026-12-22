param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')]
    [string]$Repository,
    [string]$Notes = 'Lumo-Hub 新版本',
    [string]$Tag = '',
    [string]$OutputDirectory = ''
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$configPath = Join-Path $projectRoot 'src-tauri\tauri.conf.json'
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
$version = [string]$config.version
if ([string]::IsNullOrWhiteSpace($Tag)) { $Tag = "v$version" }

$bundleDir = Join-Path $projectRoot 'src-tauri\target\release\bundle\nsis'
$installerName = "Lumo-Hub_${version}_x64-setup.exe"
$installerPath = Join-Path $bundleDir $installerName
$signaturePath = "$installerPath.sig"
if (!(Test-Path -LiteralPath $installerPath -PathType Leaf)) {
    throw "找不到安装包：$installerPath。请先执行 pnpm run tauri:build。"
}
if (!(Test-Path -LiteralPath $signaturePath -PathType Leaf)) {
    throw "找不到签名文件：$signaturePath。请检查 Tauri updater 签名配置。"
}
$signature = [System.IO.File]::ReadAllText($signaturePath).Trim()
if ([string]::IsNullOrWhiteSpace($signature)) { throw '签名文件为空。' }

# Use the same minisign parser and verification mode as the Tauri updater.
& cargo run --quiet --manifest-path (Join-Path $projectRoot 'src-tauri\Cargo.toml') --example verify-update -- $configPath $installerPath $signaturePath
if ($LASTEXITCODE -ne 0) { throw '更新签名验证失败，已停止生成发布清单。' }

$release = [ordered]@{
    version = $version
    notes = $Notes
    pub_date = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = @{
        'windows-x86_64' = @{
            url = "https://github.com/$Repository/releases/download/$([uri]::EscapeDataString($Tag))/$([uri]::EscapeDataString($installerName))"
            signature = $signature
        }
    }
}
$releaseDir = if ([string]::IsNullOrWhiteSpace($OutputDirectory)) { Join-Path $projectRoot 'release' } else { $OutputDirectory }
New-Item -ItemType Directory -Path $releaseDir -Force | Out-Null
$manifestPath = Join-Path $releaseDir 'latest.json'
$json = $release | ConvertTo-Json -Depth 8
[System.IO.File]::WriteAllText($manifestPath, $json, [System.Text.UTF8Encoding]::new($false))
$written = [System.IO.File]::ReadAllText($manifestPath) | ConvertFrom-Json
if ($written.platforms.'windows-x86_64'.signature -cne $signature -or $written.version -cne $version -or $written.platforms.'windows-x86_64'.url -cne $release.platforms.'windows-x86_64'.url) {
    throw '生成的更新清单与安装包信息不一致，请勿发布。'
}
Write-Output "更新清单：$manifestPath"
Write-Output "安装包：$installerPath"
Write-Output "签名文件：$signaturePath"
