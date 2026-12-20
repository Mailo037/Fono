$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
& (Join-Path (Split-Path -Parent (Split-Path -Parent $root)) 'build.ps1') -Plugin
