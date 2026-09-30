$ErrorActionPreference = 'Stop'
$pomyPython = if ($env:PYTHON) { $env:PYTHON } else { 'python' }
& $pomyPython (Join-Path $PSScriptRoot 'build-release.py') --platform windows @args
if ($null -ne $LASTEXITCODE) { exit $LASTEXITCODE }
exit 1
