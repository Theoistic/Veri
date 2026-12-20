# Run from the repository root after building the CLI and packaging the VSIX.
param([string]$Package = 'target/rc-0.3.0/veri-0.3.0.vsix')
$ErrorActionPreference = 'Stop'
$base = Join-Path (Resolve-Path target) ("editor-" + [guid]::NewGuid().ToString("N"))
$work = Join-Path $base 'work'
New-Item -ItemType Directory -Path "$work\.vscode" -Force | Out-Null
@{ "veri.path" = (Resolve-Path target/release/veri.exe).Path } |
    ConvertTo-Json | Set-Content "$work\.vscode\settings.json" -Encoding utf8
Set-Content "$work\sample.veri" "answer 1" -Encoding ascii
Copy-Item -LiteralPath $Package -Destination "$base\editor.zip"
Expand-Archive -LiteralPath "$base\editor.zip" -DestinationPath $base
$code = Join-Path (Split-Path (Split-Path (Get-Command code.cmd).Source)) "Code.exe"
$test = (Resolve-Path tools/editor-test.cjs).Path
$arguments = @(
    "--user-data-dir=`"$base\user`"", "--extensions-dir=`"$base\extensions`"",
    "--extensionDevelopmentPath=`"$base\extension`"", "--extensionTestsPath=`"$test`"",
    "--disable-extensions", "--disable-workspace-trust", "--skip-welcome",
    "--disable-updates", "--disable-telemetry", "`"$work`""
)
$process = Start-Process -FilePath $code -WindowStyle Hidden -PassThru -ArgumentList $arguments `
    -RedirectStandardOutput "$base\output.log" -RedirectStandardError "$base\error.log"
if (!$process.WaitForExit(60000)) { throw "Test timeout. Logs in $base" }
$report = Get-Content "$work\report.txt" -Raw
if ($process.ExitCode -ne 0 -or !$report.StartsWith("Passed")) { throw "$report. Logs in $base" }
Write-Output $report
