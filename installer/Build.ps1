param([string]$Compiler = "$PSScriptRoot\tools\InnoSetup\ISCC.exe")
$ErrorActionPreference = 'Stop'
$manifest = Join-Path $PSScriptRoot 'Assets.iss'
$project = (Resolve-Path "$PSScriptRoot\..").Path
$root = (Resolve-Path "$project\assets").Path
$cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
$cargoExe = if ($cargo) { $cargo.Source } else { "$HOME\.cargo\bin\cargo.exe" }
$target = Join-Path $project 'target'
[IO.Directory]::CreateDirectory($target) | Out-Null
if ((Get-Item -LiteralPath $target -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
    throw 'Refusing a redirected target directory'
}
# target also contains hand-written tools and animation inputs. Only this build
# owns the new directory, never the whole Cargo target tree.
$buildDir = 'target\package-' + [guid]::NewGuid().ToString('N')
$stage = (New-Item -ItemType Directory -Path (Join-Path $project $buildDir)).FullName
function Invoke-PackageBuild {
    Push-Location -LiteralPath $project
    $oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
    try {
        $flags = @()
        if ($oldFlags) { $flags += $oldFlags }
        elseif ($env:RUSTFLAGS) { $flags += $env:RUSTFLAGS -split '\s+' }
        $flags += "--remap-path-prefix=$project=/file-princess"
        if ($env:CARGO_HOME) { $flags += "--remap-path-prefix=$env:CARGO_HOME=/cargo" }
        $flags += "--remap-path-prefix=$HOME=/home/build"
        $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
        & $cargoExe build --release --locked --bin file-princess --target x86_64-pc-windows-msvc --target-dir $stage
        if ($LASTEXITCODE) { throw 'Rust release build failed' }
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
        Pop-Location
    }
    $binary = Join-Path $stage 'x86_64-pc-windows-msvc\release\file-princess.exe'
    $bytes = [IO.File]::ReadAllBytes($binary)
    foreach ($encoding in @([Text.Encoding]::UTF8, [Text.Encoding]::Unicode)) {
        $text = $encoding.GetString($bytes)
        foreach ($prefix in @($HOME, $project, $env:CARGO_HOME)) {
            if ($prefix -and ($text.Contains($prefix) -or $text.Contains($prefix.Replace('\','/')))) {
                throw 'Private build path found in application binary'
            }
        }
    }
    $known = @{}
    # Retain fingerprints from earlier releases to distinguish defaults from edits.
    foreach ($line in Get-Content -LiteralPath $manifest -Encoding UTF8) {
        if ($line -match "RefreshAsset\('([^']+)', '([|a-f0-9]+)'\)") {
            $known[$Matches[1]] = $Matches[2]
        } elseif ($line.Trim()) { throw "Unexpected asset entry: $line" }
    }
    $rows = foreach ($file in Get-ChildItem -LiteralPath $root -Recurse -File | Sort-Object FullName) {
        $rel = $file.FullName.Substring($root.Length + 1)
        if ($rel -match "['{}]") { throw "Unsupported asset path: $rel" }
        $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        $history = @($known[$rel] -split '\|') + @($hash)
        $hashes = ($history | Where-Object { $_ } | Sort-Object -Unique) -join '|'
        $folder = [IO.Path]::GetDirectoryName("assets\$rel")
        'Source: "{#Payload}\assets\' + $rel + '"; DestDir: "{app}\' + $folder + '"; Flags: ignoreversion; Check: RefreshAsset(''' + $rel + ''', ''|' + $hashes + '|'')'
    }
    if (!$rows) { throw 'No assets found' }
    [IO.File]::WriteAllLines($manifest, [string[]]$rows, [Text.UTF8Encoding]::new($true))
    $scriptPath = Join-Path $PSScriptRoot 'FilePrincess.iss'
    $output = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\安装包输出'))
    [IO.Directory]::CreateDirectory($output) | Out-Null
    if ((Get-Item -LiteralPath $output).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected output junction' }
    $release = [regex]::Match([IO.File]::ReadAllText($scriptPath), '(?m)^#define Version "(\d+\.\d+\.\d+)"').Groups[1].Value
    if (!$release) { throw 'Invalid version' }
    $name = "File_Princess_Setup_$($release)_x64.exe"
    $older = foreach ($file in Get-ChildItem -LiteralPath $output -File) {
        if ($file.Name -match '^File_Princess_Setup_(\d+\.\d+\.\d+)_x64\.exe$') {
            $previous = [version]$Matches[1]
            if ($previous -gt [version]$release) { throw 'A newer release already exists' }
            if ($previous -lt [version]$release) { $file.FullName }
        }
    }
    & $Compiler "/DBuildDir=$buildDir" "/O$stage" $scriptPath
    if ($LASTEXITCODE) { throw 'Installer compilation failed' }
    $source = Join-Path $stage $name
    $dest = Join-Path $output $name
    if ((Get-Item -LiteralPath $source).VersionInfo.FileVersion.Trim() -ne "$release.0") { throw 'Unexpected build version' }
    Copy-Item -LiteralPath $source -Destination $dest -Force
    if ((Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $dest).Hash) { throw 'Installer verification failed' }
    foreach ($path in $older) { Remove-Item -LiteralPath $path }
    Write-Output $dest
}

function Clear-KnownTestOutputs {
    # Match only known output names in their original directories. Never recurse.
    $patterns = @{
        '.' = '^(label-test\.png|desktop-cover\.png|diagnostic\.log|user-install-\d+\.log)$'
        'upgrade-test' = '^(Verify\d+\.exe|mock\.exe|uninstall\.png|(\d+|un\d*|downgrade|first|second|repair)\.log)$'
        'setup-test' = '^(Verify\.exe|install\.log)$'
        'fixed-tests' = '^((intro|return|stack|circus)\.mp4|diagnostic\.log)$'
        'setup-release' = '^File_Princess_Setup_\d+\.\d+\.\d+_x64\.exe$'
    }
    foreach ($key in $patterns.Keys) {
        $folder = Join-Path $target $key
        if (!(Test-Path -LiteralPath $folder -PathType Container)) { continue }
        if ((Get-Item -LiteralPath $folder -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
        foreach ($file in Get-ChildItem -LiteralPath $folder -File) {
            if ($file.Name -match $patterns[$key] -and !($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                Remove-Item -LiteralPath $file.FullName -ErrorAction Continue
            }
        }
    }
    $diagnostic = Join-Path $project 'diagnostic.log'
    if (Test-Path -LiteralPath $diagnostic -PathType Leaf) {
        $file = Get-Item -LiteralPath $diagnostic -Force
        if (!($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -and $file.Length -lt 1024 -and
            (Get-Content -LiteralPath $diagnostic -Raw) -match '^count=\d+ files=\d+ exist=\d+ icons=\d+ (labels=\d+ )?bin=(true|false) home=(true|false)( origin=[^\r\n]+)?\s*$') {
            Remove-Item -LiteralPath $diagnostic -ErrorAction Continue
        }
    }
}

try {
    Invoke-PackageBuild
    Clear-KnownTestOutputs
} finally {
    # Also release this run's private build cache if compilation fails.
    if ([IO.Path]::GetDirectoryName($stage) -eq $target -and
        [IO.Path]::GetFileName($stage) -match '^package-[a-f0-9]{32}$' -and
        (Resolve-Path -LiteralPath $stage).Path -eq $stage -and
        !((Get-Item -LiteralPath $target -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        !((Get-Item -LiteralPath $stage -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        !(Get-ChildItem -LiteralPath $stage -Force -Recurse -Attributes ReparsePoint)) {
        Remove-Item -LiteralPath $stage -Recurse -Force
    } else {
        Write-Warning "Skipped cleanup of unexpected build path: $stage"
    }
}
