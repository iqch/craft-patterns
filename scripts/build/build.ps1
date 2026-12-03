# Copyright (c) 2026 craft-patterns contributors.
# SPDX-License-Identifier: MIT OR Apache-2.0
# Shared build / verification runner. Called by build.cmd and check.cmd.
# The default release pipeline verifies, builds, and publishes sources to origin/main.
[CmdletBinding()]
param(
    [ValidateSet('release', 'local', 'debug', 'check', 'test', 'verify')]
    [string]$Mode = 'release'
)

$ErrorActionPreference = 'Stop'
$root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
$timer = [System.Diagnostics.Stopwatch]::StartNew()
$exitCode = 1
$script:reportWriter = $null
$script:cargoExecutable = $null
$script:gitExecutable = $null

function Write-Report {
    param([AllowEmptyString()][string]$Message)
    [Console]::Out.WriteLine($Message)
    if ($null -ne $script:reportWriter) {
        $script:reportWriter.WriteLine($Message)
        $script:reportWriter.Flush()
    }
}

function Invoke-NativeStep {
    param(
        [string]$Title,
        [string]$Executable,
        [string[]]$Arguments
    )
    Write-Report ''
    Write-Report ('[Craft Patterns] {0}' -f $Title)
    Write-Report ('[Craft Patterns] {0} {1}' -f ([System.IO.Path]::GetFileNameWithoutExtension($Executable)), ($Arguments -join ' '))

    # PowerShell 5.1 wraps native stderr as ErrorRecord when merging streams.
    $previousPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $nativeExitCode = 1
    try {
        $global:LASTEXITCODE = 1
        & $Executable @Arguments 2>&1 | ForEach-Object {
            Write-Report ([string]$_)
        }
        $nativeExitCode = [int]$LASTEXITCODE
    }
    finally {
        $ErrorActionPreference = $previousPreference
    }
    Write-Report ('[Craft Patterns] {0} exit={1}' -f $Title, $nativeExitCode)
    return $nativeExitCode
}

function Get-GitOutput {
    param([string[]]$Arguments)
    $previousPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $global:LASTEXITCODE = 1
        $result = @(& $script:gitExecutable @Arguments 2>&1 | ForEach-Object { [string]$_ })
        if ([int]$LASTEXITCODE -ne 0) {
            throw ('git {0} failed (exit {1}): {2}' -f ($Arguments -join ' '), $LASTEXITCODE, ($result -join ' '))
        }
        return (($result -join "`n").Trim())
    }
    finally {
        $ErrorActionPreference = $previousPreference
    }
}

function Assert-GitStep {
    param([string]$Title, [string[]]$Arguments)
    $code = Invoke-NativeStep -Title $Title -Executable $script:gitExecutable -Arguments $Arguments
    if ($code -ne 0) {
        throw ('{0} failed with exit code {1}' -f $Title, $code)
    }
}

function Publish-AfterRelease {
    if ($env:CRAFT_PATTERNS_NO_PUBLISH -eq '1') {
        Write-Report '[Craft Patterns] GitHub publish skipped: CRAFT_PATTERNS_NO_PUBLISH=1'
        return
    }

    $git = Get-Command git -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -eq $git) {
        throw 'Git executable not found; release built successfully, but sources were NOT published.'
    }
    $script:gitExecutable = $git.Source

    $repoRoot = Get-GitOutput -Arguments @('rev-parse', '--show-toplevel')
    $resolvedRepoRoot = [System.IO.Path]::GetFullPath($repoRoot).TrimEnd([char[]]@('\', '/'))
    $resolvedRoot = [System.IO.Path]::GetFullPath($root).TrimEnd([char[]]@('\', '/'))
    if (-not [string]::Equals($resolvedRepoRoot, $resolvedRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw 'Git repository root differs from craft-patterns root. Automatic publication refused.'
    }

    $branch = Get-GitOutput -Arguments @('symbolic-ref', '--quiet', '--short', 'HEAD')
    if ($branch -cne 'main') {
        throw ('Automatic publication requires the main branch; current branch: {0}' -f $branch)
    }

    $remote = Get-GitOutput -Arguments @('remote', 'get-url', 'origin')
    if ($remote -notmatch '(?i)^(?:https://github\.com/|ssh://git@github\.com/|git@github\.com:)(?:iqch/craft-patterns)(?:\.git)?/?$') {
        throw 'origin does not point to github.com/iqch/craft-patterns. Automatic publication refused.'
    }
    Write-Report '[Craft Patterns] GitHub target verified: iqch/craft-patterns (origin/main)'

    # Compare remote history *before* making a new commit. Do not force-push or rebase.
    Assert-GitStep -Title 'Fetch current origin/main' -Arguments @('fetch', '--no-tags', 'origin', 'main')
    $remoteHead = Get-GitOutput -Arguments @('rev-parse', '--verify', 'FETCH_HEAD')
    $previousPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $global:LASTEXITCODE = 1
        & $script:gitExecutable merge-base --is-ancestor $remoteHead HEAD 2>&1 | ForEach-Object {
            Write-Report ([string]$_)
        }
        $ancestryCode = [int]$LASTEXITCODE
    }
    finally {
        $ErrorActionPreference = $previousPreference
    }
    if ($ancestryCode -ne 0) {
        throw 'origin/main contains commits not in local main (or histories differ). No commit/push attempted; update local main manually.'
    }

    # Sync all tracked/untracked project sources. Existing .gitignore excludes target and reports.
    Assert-GitStep -Title 'Stage project sources' -Arguments @('add', '-A', '--', '.')
    $previousPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $global:LASTEXITCODE = 2
        & $script:gitExecutable diff --cached --quiet --exit-code
        $diffCode = [int]$LASTEXITCODE
    }
    finally {
        $ErrorActionPreference = $previousPreference
    }

    if ($diffCode -eq 1) {
        $message = 'build: sync craft-patterns after verified release (' + (Get-Date -Format 'yyyy-MM-dd HH:mm') + ')'
        Assert-GitStep -Title 'Commit verified sources' -Arguments @('commit', '-m', $message)
    }
    elseif ($diffCode -eq 0) {
        Write-Report '[Craft Patterns] No source changes to commit.'
    }
    else {
        throw ('git diff --cached failed with exit code {0}' -f $diffCode)
    }

    Assert-GitStep -Title 'Publish origin/main' -Arguments @('push', 'origin', 'main')
    Write-Report '[Craft Patterns] GitHub publication PASSED.'
}

try {
    $reportsDir = Join-Path $PSScriptRoot 'reports'
    [System.IO.Directory]::CreateDirectory($reportsDir) | Out-Null
    $dateStamp = Get-Date -Format 'yyyyMMdd_HHmmss'
    $reportKind = if ($Mode -eq 'verify') { 'check' } else { 'build-' + $Mode }
    $reportPath = Join-Path $reportsDir ('{0}-{1}-pid{2}.log' -f $reportKind, $dateStamp, $PID)
    $encoding = New-Object System.Text.UTF8Encoding($false)
    $script:reportWriter = New-Object System.IO.StreamWriter($reportPath, $false, $encoding)
    $script:reportWriter.AutoFlush = $true

    Write-Report ('[Craft Patterns] mode={0} started={1}' -f $Mode, (Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz'))
    Write-Report ('[Craft Patterns] root={0}' -f $root)
    Write-Report ('[Craft Patterns] report={0}' -f $reportPath)

    Set-Location -LiteralPath $root
    if (-not (Test-Path -LiteralPath (Join-Path $root 'Cargo.toml') -PathType Leaf)) {
        throw 'Cargo.toml not found in craft-patterns project root.'
    }
    $cargo = Get-Command cargo -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -eq $cargo) {
        throw 'Cargo executable not found on PATH.'
    }
    $script:cargoExecutable = $cargo.Source

    if ($env:CARGO_BUILD_JOBS -match '^[1-9][0-9]*$') {
        $jobs = [int]$env:CARGO_BUILD_JOBS
    } elseif ($Mode -eq 'release') {
        $jobs = 4
    } else {
        $jobs = 8
    }
    $env:CARGO_BUILD_JOBS = [string]$jobs
    if (($Mode -eq 'verify' -or $Mode -eq 'test' -or $Mode -eq 'release') -and -not $env:RUST_TEST_THREADS) {
        $env:RUST_TEST_THREADS = '1'
    }
    Write-Report ('[Craft Patterns] cargo jobs={0} test threads={1}' -f $jobs, $env:RUST_TEST_THREADS)

    if ($Mode -eq 'verify' -or $Mode -eq 'release') {
        $total = if ($Mode -eq 'release') { 6 } else { 5 }
        $steps = @(
            @{ Name = ('[1/{0}] Formatting' -f $total); Args = @('fmt', '--all', '--', '--check') },
            @{ Name = ('[2/{0}] Cargo check' -f $total); Args = @('check', '--all-targets') },
            @{ Name = ('[3/{0}] Clippy' -f $total); Args = @('clippy', '--all-targets', '--', '-D', 'warnings') },
            @{ Name = ('[4/{0}] Tests' -f $total); Args = @('test', '--all-targets') },
            @{ Name = ('[5/{0}] Documentation tests' -f $total); Args = @('test', '--doc') }
        )
        if ($Mode -eq 'release') {
            $steps += @{ Name = '[6/6] Release build'; Args = @('build', '--release', '--all-targets') }
        }
    } else {
        $cargoArgs = switch ($Mode) {
            'local'   { @('build', '--offline', '--all-targets') }
            'debug'   { @('build', '--all-targets') }
            'check'   { @('check', '--all-targets') }
            'test'    { @('test', '--all-targets') }
        }
        $steps = @(@{ Name = 'Build mode: ' + $Mode; Args = $cargoArgs })
    }

    $exitCode = 0
    foreach ($step in $steps) {
        $exitCode = Invoke-NativeStep -Title $step.Name -Executable $script:cargoExecutable -Arguments $step.Args
        if ($exitCode -ne 0) { break }
    }
    if ($exitCode -ne 0) {
        Write-Report ('[Craft Patterns] BUILD/CHECK FAILED exit={0}; no GitHub publication' -f $exitCode)
    }
    else {
        Write-Report '[Craft Patterns] BUILD/CHECK PASSED'
        if ($Mode -eq 'release') {
            Publish-AfterRelease
        }
        $exitCode = 0
        Write-Report '[Craft Patterns] PASSED'
    }
}
catch {
    Write-Report ('[Craft Patterns] ERROR: {0}' -f $_.Exception.Message)
    Write-Report '[Craft Patterns] FAILED; verify report for build or publication details'
    $exitCode = 1
}
finally {
    $timer.Stop()
    Write-Report ('[Craft Patterns] elapsed={0}' -f $timer.Elapsed.ToString('hh\:mm\:ss'))
    if ($null -ne $script:reportWriter) {
        $script:reportWriter.Dispose()
    }
}
exit $exitCode
