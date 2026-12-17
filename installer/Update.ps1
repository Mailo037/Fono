$ErrorActionPreference = 'Stop'
$parent = Get-Process -Id $env:FONO_PID -ErrorAction SilentlyContinue
if ($parent -and !$parent.WaitForExit(30000)) { exit 1 }
$failed = $true
try {
    $lock = [IO.File]::Open($env:FONO_SETUP, 'Open', 'Read', 'Read')
    try {
        if ((Get-FileHash -InputStream $lock -Algorithm SHA256).Hash -ne $env:FONO_HASH) { throw 'SHA-256' }
        $setup = Start-Process -FilePath $env:FONO_SETUP -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOCLOSEAPPLICATIONS' -WindowStyle Hidden -Wait -PassThru
        $failed = $setup.ExitCode -ne 0
    } finally { $lock.Dispose() }
    if (!$failed) { Remove-Item -LiteralPath $env:FONO_SETUP -ErrorAction SilentlyContinue }
} finally {
    if ($failed) { $env:FONO_UPDATE_FAILED = '1' }
    Start-Process -FilePath $env:FONO_APP
}
