# Puts Lakerek on Windows, with everything it needs:
#   powershell -c "irm https://raw.githubusercontent.com/Itihaas-Sarthi/lakerek/main/install.ps1 | iex"
# It lives in the folder .lakerek in your own folder, and the word  lakerek  works in every new window.
# Run the same line again to get the newest one. To take it away again (Rust stays):
#   powershell -ExecutionPolicy Bypass -File $HOME\.lakerek\install.ps1 -Remove
param([string]$To = "$HOME\.lakerek", [switch]$Remove, [switch]$NoPath)

function Install-Lakerek($To, $Remove, $NoPath, $Here) {
  $ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
  # a program's own messages aren't mistakes
  function Invoke-Quiet($log, $exe, $what) {
    $ErrorActionPreference = 'Continue'
    & $exe @what 2>&1 | ForEach-Object { "$_" } | Out-File -Encoding utf8 $log
    $global:LASTEXITCODE -eq 0
  }
  # your PATH, with things like %USERPROFILE% in it left as they are
  function Edit-Path($add, $drop) {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    $was = [string]$k.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    $all = @($was -split ';' | Where-Object { $_ -and $_ -ne $add -and $_ -ne $drop }); if ($add) { $all += $add }
    $now = $all -join ';'
    if ($now -ne $was) {
      $k.SetValue('Path', $now, 'ExpandString')
      # tells Windows that it changed
      [Environment]::SetEnvironmentVariable('LAKEREK_X', '1', 'User'); [Environment]::SetEnvironmentVariable('LAKEREK_X', $null, 'User')
    }
    $k.Close()
  }
  $To = [IO.Path]::GetFullPath($To); $mark = Join-Path $To '.made-by-install'
  if ($Remove) {
    # only a folder that this file made
    if (-not (Test-Path -LiteralPath $mark)) { throw "There's no Lakerek in $To." }
    Remove-Item -LiteralPath $To -Recurse -Force
    if (-not $NoPath) { Edit-Path $null $To }
    Write-Host "Lakerek is gone from $To. Your own programs are still there."; return
  }
  if ((Test-Path -LiteralPath $To) -and -not (Test-Path -LiteralPath $mark)) { throw "$To is already there, and it isn't mine. Pick another folder:  install.ps1 -To C:\some\folder" }
  $tmp = Join-Path ([IO.Path]::GetTempPath()) ('lakerek-' + [Guid]::NewGuid().ToString('N')); New-Item -ItemType Directory $tmp | Out-Null
  $kept = @{}; foreach ($n in 'CARGO_TARGET_DIR', 'CARGO_PROFILE_RELEASE_LTO', 'CARGO_PROFILE_RELEASE_CODEGEN_UNITS', 'CARGO_PROFILE_RELEASE_OPT_LEVEL', 'RUSTUP_TOOLCHAIN', 'LAKEREK_NO_ASK') { $kept[$n] = [Environment]::GetEnvironmentVariable($n) }
  try {
    # the source: next to this file, or from GitHub
    if ($Here -and (Test-Path -LiteralPath (Join-Path $Here 'compiler\Cargo.toml'))) { $from = $Here } else {
      Write-Host 'Getting Lakerek...'
      $branch = if ($env:LAKEREK_BRANCH) { $env:LAKEREK_BRANCH } else { 'main' }
      Invoke-WebRequest -UseBasicParsing "https://codeload.github.com/Itihaas-Sarthi/lakerek/zip/refs/heads/$branch" -OutFile "$tmp\lakerek.zip"
      Add-Type -AssemblyName System.IO.Compression.FileSystem
      [IO.Compression.ZipFile]::ExtractToDirectory("$tmp\lakerek.zip", "$tmp\src")
      $from = (Get-ChildItem "$tmp\src" -Directory)[0].FullName
    }
    # Rust
    $cargo = if ($env:CARGO_HOME) { "$env:CARGO_HOME\bin" } else { "$HOME\.cargo\bin" }
    if (($env:Path -split ';') -notcontains $cargo) { $env:Path += ";$cargo" }
    $gnu = 'stable-x86_64-pc-windows-gnu'
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
      Write-Host 'Getting Rust, which Lakerek uses to make fast programs...'
      Invoke-WebRequest -UseBasicParsing 'https://win.rustup.rs/x86_64' -OutFile "$tmp\rustup-init.exe"
      $how = @('-y', '-q', '--profile', 'minimal', '--default-host', 'x86_64-pc-windows-gnu'); if ($NoPath) { $how += '--no-modify-path' }
      if (-not (Invoke-Quiet "$tmp\rust.txt" "$tmp\rustup-init.exe" $how)) { Get-Content "$tmp\rust.txt" -Tail 5 | Write-Host; throw "I couldn't get Rust. Get it at https://rustup.rs , then run this again." }
    }
    # some computers have a Rust that needs Visual Studio, and no Visual Studio. This kind of Rust needs nothing else
    $mine = ''
    Set-Content -Encoding ascii "$tmp\a.rs" 'fn main() {}'
    if (-not (Invoke-Quiet "$tmp\rust.txt" 'rustc' @('-o', "$tmp\a.exe", "$tmp\a.rs"))) {
      Write-Host 'Getting a Rust that works without Visual Studio...'
      if (-not (Get-Command rustup -ErrorAction SilentlyContinue) -or -not (Invoke-Quiet "$tmp\rust.txt" 'rustup' @('toolchain', 'install', $gnu, '--profile', 'minimal', '--no-self-update'))) { Get-Content "$tmp\rust.txt" -Tail 8 | Write-Host; throw "The Rust on this computer can't make programs. The lines above say why." }
      $mine = $gnu; $env:RUSTUP_TOOLCHAIN = $gnu
    }
    Write-Host 'Building Lakerek. This takes a minute or two...'
    $env:CARGO_TARGET_DIR = "$tmp\target"; $env:CARGO_PROFILE_RELEASE_LTO = 'false'; $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'; $env:CARGO_PROFILE_RELEASE_OPT_LEVEL = '1'
    if (-not (Invoke-Quiet "$tmp\build.txt" 'cargo' @('build', '--release', '--quiet', '--manifest-path', "$from\compiler\Cargo.toml"))) { Get-Content "$tmp\build.txt" -Tail 20 | Write-Host; throw "Lakerek didn't build. The lines above say why." }

    New-Item -ItemType Directory -Force $To | Out-Null; Set-Content -LiteralPath $mark ''
    try { Copy-Item "$tmp\target\release\lakerek.exe" "$To\lakerek.exe" -Force } catch { throw 'Lakerek is running right now. Close the programs that use it (VS Code too), then run this again.' }
    if ($mine) { Set-Content -Encoding ascii "$To\rust.txt" $mine } elseif (Test-Path -LiteralPath "$To\rust.txt") { Remove-Item -LiteralPath "$To\rust.txt" }
    foreach ($f in 'packages', 'examples', 'vscode\lakerek.vsix', 'install.ps1', 'README.md', 'TUTORIAL.md', 'WORDS.md', 'CHANGELOG.md', 'LICENSE', 'NOTICE', 'docs-*.md') {
      if (Test-Path "$from\$f") { Copy-Item "$from\$f" $To -Recurse -Force }
    }
    # does it make a program that runs?
    Set-Content -Encoding ascii "$tmp\try.lak" 'print("works")'; $env:LAKEREK_NO_ASK = '1'
    if (-not (Invoke-Quiet "$tmp\try.txt" "$To\lakerek.exe" @('run', "$tmp\try.lak")) -or -not ((Get-Content "$tmp\try.txt" -Raw) -match 'works')) { Get-Content "$tmp\try.txt" | Write-Host; throw "Lakerek is there, but it couldn't make a program. The lines above say why." }

    if (-not $NoPath) { Edit-Path $To $null }
    $new = ($env:Path -split ';') -notcontains $To; if ($new) { $env:Path += ";$To" }
    # colours and help in VS Code
    if (-not $NoPath) {
      foreach ($c in 'code', 'cursor', 'codium') {
        if ((Get-Command "$c.cmd" -ErrorAction SilentlyContinue) -and (Invoke-Quiet "$tmp\code.txt" "$c.cmd" @('--install-extension', "$To\lakerek.vsix", '--force'))) { Write-Host "Added Lakerek to $c." }
      }
    }
    Write-Host ''; Write-Host "Done! $((& "$To\lakerek.exe" version | Select-Object -First 1)) is ready." -ForegroundColor Green
    Write-Host 'Open a new window of this kind, then type:'; Write-Host '  lakerek play'
  } finally {
    foreach ($n in $kept.Keys) { [Environment]::SetEnvironmentVariable($n, $kept[$n]) }
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
  }
}
try { Install-Lakerek $To $Remove $NoPath $PSScriptRoot } catch { Write-Host ''; Write-Host $_.Exception.Message -ForegroundColor Red; if ($PSCommandPath) { exit 1 } }
