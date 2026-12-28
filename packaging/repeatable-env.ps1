<#
.SYNOPSIS
  Settings that make a build give the same bytes on any computer. Dot-source it.

.DESCRIPTION
  Used by packaging/windows/package.ps1 and mobile/android/build.ps1; packaging/repeatable-env.sh
  is the same for Linux and macOS and says why each setting is there. See docs/RELEASING.md,
  "Repeatable builds". It only defines functions: each caller sets its own environment.
#>

# The time of the commit being built, in seconds since 1970, unless SOURCE_DATE_EPOCH says so.
function Get-SourceDateEpoch([string] $Root) {
  if ($env:SOURCE_DATE_EPOCH) { return $env:SOURCE_DATE_EPOCH }
  $epoch = git -C $Root -c log.showSignature=false log -1 --format=%ct HEAD
  if ($LASTEXITCODE -ne 0 -or $epoch -notmatch '^\d+$') {
    throw 'No git commit to take the time from: set SOURCE_DATE_EPOCH.'
  }
  return $epoch
}

# "folder=replacement" pairs. The last match wins, so inner folders come after the folders
# that hold them. $Toolchain is empty or rustup's +version.
function Get-RepeatablePrefix([string] $Root, [string] $TargetDir, [string[]] $Toolchain = @()) {
  $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
  Push-Location $Root
  try {
    $sysroot = rustc @Toolchain --print sysroot
    if ($LASTEXITCODE -ne 0) { throw 'rustc --print sysroot failed.' }
    $commit = (rustc @Toolchain -vV | Select-String '^commit-hash: (.+)$').Matches[0].Groups[1].Value
  } finally { Pop-Location }
  return @(
    "$cargoHome=/cargo"
    "$Root=/veil"
    "$TargetDir=/veil/target"
    "$sysroot=/rust"
    "$sysroot\lib\rustlib\src\rust=/rustc/$commit"
  )
}

# CARGO_ENCODED_RUSTFLAGS: the caller's flags, then $Extra, then the folders. Flags are
# separated with 0x1f, so folders may contain spaces. As in cargo, a CARGO_ENCODED_RUSTFLAGS the
# caller set replaces RUSTFLAGS, so a script passes the flags it needs itself in $Extra.
function Get-RepeatableRustFlags([string[]] $Prefix, [string[]] $Extra = @()) {
  $own = if ($env:CARGO_ENCODED_RUSTFLAGS) { $env:CARGO_ENCODED_RUSTFLAGS -split [char]0x1f }
         else { "$env:RUSTFLAGS" -split '\s+' | Where-Object { $_ } }
  return (@($own) + $Extra + @($Prefix | ForEach-Object { "--remap-path-prefix=$_" })) -join [char]0x1f
}

# The same folders as C compiler flags: $Option is `/pathmap:` or `-ffile-prefix-map=`.
function Get-RepeatableCFlags([string] $Own, [string[]] $Prefix, [string] $Option) {
  $flags = @($Own | Where-Object { $_ })
  foreach ($pair in $Prefix) {
    # shortcut: the cc crate splits CFLAGS at spaces, so such a folder stays in the programs.
    # Build in a folder without spaces to compare hashes.
    if ($pair -match '\s') { Write-Warning "'$pair' has a space: C code keeps the folder's name" }
    else { $flags += "$Option$pair" }
  }
  return $flags -join ' '
}
