#Requires -Version 7.4
[CmdletBinding()]
param(
    [switch]$Package,
    [string]$Tag,
    [string]$OutputDirectory,
    [string]$InnoArchive
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-StrictMode -Version Latest

function Test-SwitcherBinary([string]$Path, [int]$Machine) {
    $image = [IO.File]::ReadAllBytes($Path)
    if (![Text.Encoding]::Latin1.GetString($image).Contains($modelBytes, [StringComparison]::Ordinal)) {
        throw "Missing v15 weights in $Path"
    }
    $offset = [BitConverter]::ToInt32($image, 60)
    if ([BitConverter]::ToUInt32($image, $offset) -ne 0x4550 -or
        [BitConverter]::ToUInt16($image, $offset + 4) -ne $Machine -or
        [BitConverter]::ToUInt16($image, $offset + 92) -ne 2) {
        throw "Expected a Windows GUI executable for machine $Machine at $Path"
    }
}

function Copy-Licenses($Metadata, [string]$Destination) {
    $licenses = New-Item -ItemType Directory -Path "$Destination/Licenses"
    Copy-Item LICENSE "$licenses/Switcher.txt"
    foreach ($name in 'README_en_US.txt', 'README_ru_RU.txt', 'NOTICE.txt') {
        Copy-Item "dictionaries/$name" $licenses
    }
    if (!(Select-String -LiteralPath "$licenses/NOTICE.txt" -SimpleMatch 'CC BY-SA 4.0' -Quiet)) {
        throw 'Missing dictionary attribution'
    }
    $texts = foreach ($crate in $Metadata.packages | Sort-Object name, version) {
        if ($crate.id -eq $Metadata.resolve.root) { continue }
        $files = Get-ChildItem (Split-Path $crate.manifest_path) -File |
            Where-Object Name -Match '^(license|copying|notice|unlicense)' | Sort-Object Name
        if (!$files -or !$crate.license) { throw "Missing license: $($crate.name)" }
        foreach ($file in $files) {
            $text = [IO.File]::ReadAllText($file.FullName).Trim()
            if (!$text) { throw "Empty license: $file" }
            "=== $($crate.name) $($crate.version) / $($file.Name) ===`n$text`n"
        }
    }
    $texts | Set-Content "$licenses/Libraries.txt" -Encoding utf8BOM
}

function Get-InnoCompiler([string]$Work) {
    $archive = $InnoArchive
    if (!$archive) {
        $archive = "$Work/inno.zip"
        $url = 'https://api.nuget.org/v3-flatcontainer/tools.innosetup/6.7.3/tools.innosetup.6.7.3.nupkg'
        Invoke-WebRequest $url -OutFile $archive -MaximumRetryCount 2
    }
    if ((Get-FileHash $archive).Hash -ne 'f780898e402ff80612cc8d9fcb8c6e02932bd1cb4c900ffdaa31f9341cfb49f4') {
        throw 'Unexpected Inno Setup 6.7.3 package'
    }
    [IO.Compression.ZipFile]::ExtractToDirectory($archive, "$Work/inno")
    return "$Work/inno/tools/ISCC.exe"
}

function Build-Windows([string]$Arch, [string]$Target, [int]$Machine) {
    $metadata = cargo metadata --locked --format-version 1 --filter-platform $Target | ConvertFrom-Json -Depth 100
    $binary = "$($metadata.target_directory)/$Target/release/Switcher.exe"
    $build = @('build', '--release', '--locked', '--target', $Target)
    cargo @build
    Test-SwitcherBinary $binary $Machine
    if (!$Package) { return }

    $stage = New-Item -ItemType Directory "$work/$Arch"
    Copy-Licenses $metadata $stage
    Copy-Item $binary "$stage/Switcher.exe"
    $installedHash = (Get-FileHash $binary).Hash
    Copy-Item assets/active.ico $stage
    Copy-Item "$(Split-Path $compiler)/license.txt" "$stage/Licenses/InnoSetup.txt"
    & $compiler /Qp "/DArch=$Arch" "/DVersion=$version" "/DInputDir=$stage" "/DReleaseDir=$release" "$PSScriptRoot/setup.iss"
    $setup = Get-Item "$release/Switcher-$version-Setup-$Arch.exe"
    if ($setup.Length -lt 1000000 -or [BitConverter]::ToUInt16([IO.File]::ReadAllBytes($setup.FullName), 0) -ne 0x5a4d) { throw "Invalid installer: $setup" }

    cargo @build --features portable
    Test-SwitcherBinary $binary $Machine
    if ((Get-FileHash $binary).Hash -eq $installedHash) { throw "Portable feature missing on $Arch" }
    Copy-Item $binary "$stage/Switcher.exe" -Force
    Remove-Item "$stage/active.ico", "$stage/Licenses/InnoSetup.txt"
    $zip = "$release/Switcher-$version-Portable-$Arch.zip"
    [IO.Compression.ZipFile]::CreateFromDirectory($stage.FullName, $zip)
    $unpacked = "$work/check-$Arch"
    [IO.Compression.ZipFile]::ExtractToDirectory($zip, $unpacked)
    foreach ($file in Get-ChildItem $stage -Recurse -File) {
        $entry = [IO.Path]::GetRelativePath($stage.FullName, $file.FullName)
        if ((Get-FileHash "$unpacked/$entry").Hash -ne (Get-FileHash $file).Hash) {
            throw "Corrupt ZIP entry: $entry"
        }
    }
}

Push-Location "$PSScriptRoot/.."
$work = $null
$oldCache = $env:SWITCHER_DICTIONARY_CACHE
try {
    $modelDir = (Resolve-Path 'model/v15').Path
    if ($env:SWITCHER_MODEL_DIR -and (Resolve-Path $env:SWITCHER_MODEL_DIR).Path -ne $modelDir) {
        throw 'Packaging requires the bundled model'
    }
    $expected = @{
        'model.bin' = '870c402ba1cf451bcc4a1d85cc155e6d149959c2d78d9195670fdb31062e2f1d'
        'words.txt' = 'd9fb31ae6d38e3bdf9450b7929b631d0101290dcf8af0a3174ce7738c5bcb300'
        'lexicon.fst' = '747a54827e4711fb18190cd67d62786813d89f426a815864724b59b05d350ec0'
        'pairs.fst' = '211e08d5c8d6a4ed4b8c8cdc0ea841c3631782a7ab8d93ca000061c8d43cf20d'
        'grams.fst' = '2629f03e4cf2646ce235ebee2609f2d3497008e98848edada5e4f182ad6bddde'
    }
    foreach ($name in $expected.Keys) {
        if ((Get-FileHash "$modelDir/$name").Hash -ne $expected[$name]) { throw "Invalid v15 resource: $name" }
    }
    $modelBytes = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes("$modelDir/model.bin"))
    $project = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $version = $project.packages[0].version
    if ($version -cnotmatch '^\d+\.\d+\.\d+$' -or ($Tag -and $Tag -cne "v$version")) {
        throw "Expected a tag matching Cargo.toml: v$version"
    }
    if ($Package) {
        if (!$OutputDirectory) { $OutputDirectory = "$($project.target_directory)/packages/$version" }
        if (Test-Path $OutputDirectory) { throw "Output already exists: $OutputDirectory" }
        $parent = New-Item -ItemType Directory -Force (Split-Path ([IO.Path]::GetFullPath($OutputDirectory, $PWD.Path)))
        $work = New-Item -ItemType Directory "$parent/.package-$([guid]::NewGuid())"
        $release = New-Item -ItemType Directory "$work/release"
        $compiler = Get-InnoCompiler $work
    }
    if (!$oldCache) { $env:SWITCHER_DICTIONARY_CACHE = "$($project.target_directory)/dictionary-cache" }
    cargo fmt --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo clippy --locked --all-targets --features portable -- -D warnings
    Build-Windows x64 x86_64-pc-windows-msvc 0x8664
    Build-Windows x86 i686-pc-windows-msvc 0x14c
    if ($Package) {
        $files = @(Get-ChildItem $release -File | Sort-Object Name)
        if ($files.Count -ne 4) { throw 'Expected four packages' }
        $sums = foreach ($file in $files) {
            "$((Get-FileHash $file).Hash.ToLowerInvariant())  $($file.Name)"
        }
        [IO.File]::WriteAllText("$release/SHA256SUMS.txt", ($sums -join "`n") + "`n")
        [IO.Directory]::Move($release.FullName, [IO.Path]::GetFullPath($OutputDirectory, $PWD.Path))
        Write-Host "Packages: $OutputDirectory"
    }
    if ($env:GITHUB_OUTPUT) { "version=$version" >> $env:GITHUB_OUTPUT }
} finally {
    $env:SWITCHER_DICTIONARY_CACHE = $oldCache
    if ($work) { Remove-Item -LiteralPath $work.FullName -Recurse -Force }
    Pop-Location
}
