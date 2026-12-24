param([switch]$Test, [switch]$Preview, [switch]$Installer, [switch]$Plugin)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$previous = @{}
foreach ($key in 'PATH','RUSTUP_HOME','RUSTUP_TOOLCHAIN','CARGO_TARGET_DIR','RUSTC_WRAPPER','CARGO_ENCODED_RUSTFLAGS') {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key,'Process')
}
try {
    $env:PATH = "$HOME\.cargo\bin;$env:PATH"
    $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target'
    $env:RUSTUP_HOME = Join-Path $env:CARGO_TARGET_DIR 'rustup'
    $env:RUSTUP_TOOLCHAIN = '1.100.1-x86_64-pc-windows-msvc'
    # GPUI exceeds the Windows command line limit through sccache.
    [Environment]::SetEnvironmentVariable('RUSTC_WRAPPER','','Process')
    if ($Plugin) {
        $version = (Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
        $pluginPath = Join-Path $PSScriptRoot 'streamdeck\com.fono.streamdeck.sdPlugin'
        if (!(Test-Path -LiteralPath (Join-Path $pluginPath 'package.json'))) { throw 'Stream Deck plugin is missing.' }
        # Run npm inside the plugin folder: some npm versions ignore --prefix for package.json.
        Push-Location -LiteralPath $pluginPath
        try {
            npm ci --omit=dev
            if ($LASTEXITCODE) { throw 'Could not install the Stream Deck dependencies.' }
        } finally {
            Pop-Location
        }
        New-Item -ItemType Directory -Force -Path 'dist' | Out-Null
        $archive = Join-Path $PSScriptRoot "dist\Fono-$version.streamDeckPlugin"
        if (Test-Path -LiteralPath $archive) { Remove-Item -LiteralPath $archive -Force }
        Compress-Archive -Path $pluginPath -DestinationPath $archive -Force
        Write-Host "Stream Deck plugin: $archive"
        return
    }
    $compiler = Join-Path $env:RUSTUP_HOME "toolchains\$env:RUSTUP_TOOLCHAIN\bin\rustc.exe"
    if (!(Test-Path -LiteralPath $compiler)) {
        if ((Get-Item -LiteralPath $PSScriptRoot).PSDrive.Free -lt 12GB) {
            throw 'The local build needs about 12 GiB of free space.'
        }
        rustup toolchain install $env:RUSTUP_TOOLCHAIN --profile minimal --no-self-update
        if ($LASTEXITCODE) {throw 'Local Rust setup failed.'}
    }
    if ($Installer) {
        $env:CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=FonoBuild"
        cargo build --release --locked -j 6
    } else {
        cargo build --locked -j 3
    }
    if ($LASTEXITCODE) {throw 'Build failed.'}
    if ($Test) {
        cargo test --locked -j 3
        if ($LASTEXITCODE) {throw 'Tests failed.'}
        cargo test --locked -j 3 --manifest-path direct\Cargo.toml --target-dir target\direct
        if ($LASTEXITCODE) {throw 'Effect tests failed.'}
        & (Join-Path $PSScriptRoot 'Direct\test.ps1')
    }
    if ($Preview -or $Installer) {
        cargo rustc --locked -j 3 --release --lib --crate-type cdylib --manifest-path Direct\Cargo.toml --target-dir target\direct -- -C target-feature=+crt-static
        if ($LASTEXITCODE) {throw 'Microphone effect not built.'}
        $stage = if ($Installer) { 'target\package\Direct' } else { 'target\debug\Direct' }
        New-Item -ItemType Directory -Force -Path $stage | Out-Null
        $dll = Join-Path $stage 'FonoDirect.dll'
        Copy-Item -LiteralPath 'target\direct\release\fono_direct.dll' -Destination $dll -Force
        $sha=(Get-FileHash -LiteralPath $dll).Hash
        $setup=(Get-Content 'Direct\setup.ps1' -Raw) -replace '[A-F0-9]{64}',$sha
        Set-Content -LiteralPath (Join-Path $stage 'setup.ps1') -Value $setup -Encoding utf8BOM -NoNewline
        if ($Installer) {
            # Ship the x64 runtime next to Fono so a clean Windows install can start it.
            $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
            $runtime = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT\vcruntime140.dll' |
                Sort-Object { (Get-Item -LiteralPath $_).VersionInfo.FileVersionRaw } -Descending |
                Select-Object -First 1
            if (!$runtime) { throw 'Redistributable Visual C++ runtime for x64 is missing.' }
            Copy-Item -LiteralPath $runtime -Destination 'target\package\vcruntime140.dll' -Force
            # MSVC embeds absolute __FILE__ strings in native dependencies.
            # Redact only the build profile prefix, preserving both string lengths.
            $bytes = [IO.File]::ReadAllBytes((Resolve-Path 'target\release\fono.exe'))
            $latin = [Text.Encoding]::Latin1
            $image = $latin.GetString($bytes)
            $neutral = 'X:\' + ('_' * ($HOME.Length - 3))
            foreach ($encoding in @([Text.Encoding]::UTF8, [Text.Encoding]::Unicode)) {
                $prefix = $latin.GetString($encoding.GetBytes($HOME + '\'))
                $replacement = $latin.GetString($encoding.GetBytes($neutral + '\'))
                if ($prefix.Length -ne $replacement.Length -and $image.Contains($prefix)) {
                    throw 'Build in a user path with ASCII characters only.'
                }
                $image = $image.Replace($prefix, $replacement)
            }
            [IO.File]::WriteAllBytes((Join-Path $PWD 'target\package\Fono.exe'), $latin.GetBytes($image))
            $iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "$([Environment]::GetFolderPath('ProgramFilesX86'))\Inno Setup 6\ISCC.exe") |
                Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
            if (!$iscc) {throw 'Inno Setup 6 is missing.'}
            $version = (Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
            & $iscc /Q "/DVersion=$version" installer\Fono.iss
            if ($LASTEXITCODE) {throw 'Installer not built.'}
            $name = "Fono-$version-Setup-x64.exe"
            $hash = (Get-FileHash -LiteralPath "dist\$name").Hash.ToLowerInvariant()
            "$hash  $name" | Set-Content -LiteralPath "dist\$name.sha256" -Encoding ascii
        } else {
            Copy-Item -LiteralPath 'Direct\install.ps1','Direct\configure.ps1' -Destination $stage -Force
            Start-Process -FilePath (Join-Path $PSScriptRoot 'target\debug\fono.exe')
        }
    }
} finally {
    foreach ($key in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($key,$previous[$key],'Process')
    }
    Pop-Location
}
