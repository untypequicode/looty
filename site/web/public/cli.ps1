# Installs or updates looty, the Looty command line client, on Windows:
#   irm https://looty.untypequicode.fr/cli.ps1 | iex
# In %LOCALAPPDATA%\Programs\looty-cli, for the current user, without administrator rights.
#
# Settings (environment variables): LOOTY_CLI_VERSION, LOOTY_CLI_DIR, LOOTY_CLI_NO_PATH=1 (leave the PATH alone),
# LOOTY_CLI_BASE (download from there instead of GitHub: tests, mirror).
#
# Runs in the caller's session: no `exit`, which would close the window, and nothing left behind (hence the block).
# No Expand-Archive nor Get-FileHash: Windows PowerShell refuses to load them under its default execution policy.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # the progress bar makes downloads many times slower in Windows PowerShell
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    if ($env:OS -ne 'Windows_NT') { throw 'looty: on Linux and macOS, run: curl -fsSL https://looty.untypequicode.fr/cli.sh | sh' }
    if (-not [Environment]::Is64BitOperatingSystem) { throw 'looty: no program is published for 32-bit Windows' }

    $base = if ($env:LOOTY_CLI_BASE) { $env:LOOTY_CLI_BASE } else { 'https://github.com/untypequicode/looty/releases/download' }
    $dir = if ($env:LOOTY_CLI_DIR) { $env:LOOTY_CLI_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\looty-cli' }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('looty-cli-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null

    function Get-LootyFile([string]$from, [string]$to) {
        foreach ($wait in 1, 3, 0) {
            try { Invoke-WebRequest -UseBasicParsing -TimeoutSec 120 -Uri $from -OutFile $to; return }
            catch {
                $status = if ($_.Exception.Response) { [int]$_.Exception.Response.StatusCode } else { 0 }
                # A missing file stays missing.
                if (-not $wait -or $status -eq 404) { throw "looty: cannot download ${from}: $($_.Exception.Message)" }
                Start-Sleep $wait
            }
        }
    }

    try {
        $version = $env:LOOTY_CLI_VERSION
        if (-not $version) {
            Get-LootyFile "$base/cli-latest/version.txt" "$tmp\version"
            $version = [IO.File]::ReadAllText("$tmp\version").Trim()
        }
        if ($version -notmatch '^[0-9A-Za-z.-]+$') { throw "looty: unexpected version: $version" }

        $name = "looty-cli-$version-windows-x86_64"
        Get-LootyFile "$base/cli-v$version/$name.zip" "$tmp\looty.zip"
        Get-LootyFile "$base/cli-v$version/$name.zip.sha256" "$tmp\sum"
        $sha = [Security.Cryptography.SHA256]::Create()
        $actual = [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes("$tmp\looty.zip"))) -replace '-', ''
        $expected = ([IO.File]::ReadAllText("$tmp\sum").Trim() -split '\s+')[0]
        if ($actual -ne $expected) { throw 'looty: the download is damaged (wrong checksum); try again' }

        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory("$tmp\looty.zip", "$tmp\out")
        $new = "$tmp\out\$name\looty.exe"
        $tried = & $new --version
        if ($LASTEXITCODE -ne 0 -or -not $tried) { throw 'looty: the program does not start on this system' }

        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        $dir = (Resolve-Path -LiteralPath $dir).ProviderPath
        $exe = Join-Path $dir 'looty.exe'
        # Windows lets a running program be renamed, not replaced.
        Get-ChildItem -LiteralPath $dir -Filter 'looty.exe.*.old' | Remove-Item -Force -ErrorAction SilentlyContinue
        if (Test-Path -LiteralPath $exe) { Move-Item -LiteralPath $exe -Destination "$exe.$([Guid]::NewGuid().ToString('N')).old" }
        Move-Item -LiteralPath $new -Destination $exe
        Get-ChildItem -LiteralPath $dir -Filter 'looty.exe.*.old' | Remove-Item -Force -ErrorAction SilentlyContinue
        Write-Host "Looty command line $version installed: $exe"

        $here = { param($path) ($path -split ';' | ForEach-Object { $_.TrimEnd('\') }) -contains $dir.TrimEnd('\') }
        if ($env:LOOTY_CLI_NO_PATH) {
            if (-not (& $here $env:Path)) { Write-Host "$dir is not in your PATH: add it to use looty from anywhere." }
        }
        else {
            # Through the registry: [Environment]::SetEnvironmentVariable would freeze the %VARIABLES% other entries use.
            $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
            try {
                $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
                if (-not (& $here ([Environment]::ExpandEnvironmentVariables($path)))) {
                    $kind = if ($path) { $key.GetValueKind('Path') } else { 'ExpandString' }
                    $key.SetValue('Path', (@($path.TrimEnd(';'), $dir) -ne '' -join ';'), $kind)
                    # Writing any variable tells the open programs that the environment changed.
                    [Environment]::SetEnvironmentVariable('LOOTY_CLI_PATH_ADDED', $null, 'User')
                    Write-Host 'Added to your PATH. Terminals that are already open must be opened again.'
                }
            }
            finally { $key.Close() }
            if (-not (& $here $env:Path)) { $env:Path = "$env:Path;$dir" }
        }
        $first = Get-Command looty -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($first -and $first.Source -ne $exe) { Write-Host "Another looty comes first in your PATH: $($first.Source)" }
        Write-Host 'Then sign in: looty login https://your-instance'
    }
    finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}
