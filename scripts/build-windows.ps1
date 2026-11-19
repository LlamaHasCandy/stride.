param(
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '..\dist'),
    [string]$ProjectDirectory = (Join-Path $PSScriptRoot '..'),
    [ValidateSet('x64','arm64')][string[]]$Architectures = @('x64','arm64'),
    [switch]$Offline,
    [switch]$RunNativeTests
)
$ErrorActionPreference = 'Stop'
$projectDirectory = [IO.Path]::GetFullPath($ProjectDirectory)
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
# Packages are immutable recovery artifacts. Choose a fresh output directory for
# another build instead of replacing an older executable, archive or checksum list.
if(Test-Path -LiteralPath (Join-Path $OutputDirectory 'SHA256SUMS.txt')){throw 'This output directory already contains package checksums. Pass a new -OutputDirectory; previous packages were preserved.'}
foreach($arch in $Architectures){
    if(Test-Path -LiteralPath (Join-Path $OutputDirectory $arch)){throw ('The '+$arch+' package directory already exists. Pass a new -OutputDirectory; existing files were preserved.')}
    if(Test-Path -Path (Join-Path $OutputDirectory ('Stride-*-windows-'+$arch+'.zip'))){throw ('A '+$arch+' archive already exists here. Pass a new -OutputDirectory; previous packages were preserved.')}
}
$cargoCommand = Get-Command cargo -ErrorAction SilentlyContinue
$env:STRIDE_CARGO = if ($cargoCommand) { $cargoCommand.Source } else { Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
$rustupExe = Join-Path (Split-Path $env:STRIDE_CARGO) 'rustup.exe'
if (-not (Test-Path -LiteralPath $env:STRIDE_CARGO)) { throw 'Rust MSVC is required.' }
$wrapper = Join-Path $projectDirectory 'scripts\cargo-msvc.cmd'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vsRoot = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vsRoot) { throw 'Visual Studio C++ Build Tools are required.' }
$redist = Get-ChildItem -LiteralPath (Join-Path $vsRoot 'VC\Redist\MSVC') -Directory | Where-Object Name -Match '^\d+\.\d+\.\d+$' | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
$targets = @{'arm64'='aarch64-pc-windows-msvc'; 'x64'='x86_64-pc-windows-msvc'}
$cargoOptions = @('--locked')
if ($Offline) { $cargoOptions += '--offline' }
$failures = [System.Collections.Generic.List[string]]::new()
Push-Location $projectDirectory
try {
    foreach ($arch in $Architectures) {
        try {
            $target = $targets[$arch]
            $installed = @(& $rustupExe target list --installed)
            if ($target -notin $installed) {
                if ($Offline) { throw "Rust target $target is missing; install it with rustup target add $target" }
                & $rustupExe target add $target
                if ($LASTEXITCODE -ne 0) { throw "Could not install $target" }
            }
            $vcArchitecture = if ($arch -eq 'arm64') { 'x64_arm64' } else { 'x64' }
            if ($RunNativeTests -and $arch -eq 'x64') {
                & $wrapper $vcArchitecture test @cargoOptions --target $target
                if ($LASTEXITCODE -ne 0) { throw 'Native tests failed; see their output.' }
            }
            & $wrapper $vcArchitecture build @cargoOptions --release --target $target
            if ($LASTEXITCODE -ne 0) { throw "Build failed for $target" }
            $source = Join-Path $projectDirectory "target\$target\release\stride-browser.exe"
            $bytes = [IO.File]::ReadAllBytes($source)
            $peOffset = [BitConverter]::ToInt32($bytes,0x3c)
            $machine = [BitConverter]::ToUInt16($bytes,$peOffset+4)
            $expected = if ($arch -eq 'arm64') { 0xAA64 } else { 0x8664 }
            if ($machine -ne $expected) { throw "Unexpected PE architecture for $arch" }
            $destination = Join-Path $OutputDirectory $arch
            New-Item -ItemType Directory -Path $destination | Out-Null
            Copy-Item -LiteralPath $source -Destination (Join-Path $destination 'Stride.exe')
            Copy-Item -LiteralPath 'stride.ico' -Destination $destination
            if ($redist) {
                $runtime = Join-Path $redist.FullName "$arch\Microsoft.VC143.CRT"
                # The ARM64 redist folder can also contain an x64 vcruntime140_1.dll.
                foreach ($dll in Get-ChildItem -LiteralPath $runtime -Filter 'vcruntime140*.dll') {
                    $runtimeBytes=[IO.File]::ReadAllBytes($dll.FullName)
                    $runtimeMachine=[BitConverter]::ToUInt16($runtimeBytes,([BitConverter]::ToInt32($runtimeBytes,0x3c)+4))
                    if ($runtimeMachine -eq $expected) { Copy-Item -LiteralPath $dll.FullName -Destination $destination }
                }
            }
            foreach ($dll in Get-ChildItem -LiteralPath $destination -Filter 'vcruntime140*.dll') {
                $runtimeBytes=[IO.File]::ReadAllBytes($dll.FullName)
                $runtimeMachine=[BitConverter]::ToUInt16($runtimeBytes,([BitConverter]::ToInt32($runtimeBytes,0x3c)+4))
                if ($runtimeMachine -ne $expected) { Remove-Item -LiteralPath $dll.FullName }
            }
            Copy-Item -LiteralPath 'scripts\PACKAGE-README.txt' -Destination (Join-Path $destination 'README.txt')
            Copy-Item -LiteralPath 'VALIDATION.md','IMPLEMENTATION.md','SECURITY-AUDIT.md','STORAGE-IDENTITY.md' -Destination $destination
            Copy-Item -LiteralPath 'assets\vendor\zxcvbn-LICENSE.txt' -Destination (Join-Path $destination 'zxcvbn-LICENSE.txt')
            $verifyIcon=[scriptblock]::Create([IO.File]::ReadAllText((Join-Path $projectDirectory 'scripts\verify-icon.ps1')))
            $iconResult=& $verifyIcon -Executable (Join-Path $destination 'Stride.exe') -Icon (Join-Path $projectDirectory 'stride.ico')
            $iconResult | Set-Content -LiteralPath (Join-Path $destination 'ICON-VERIFICATION.json') -Encoding UTF8
            $iconInfo=$iconResult|ConvertFrom-Json
            $sourcePaths=@('Cargo.toml','Cargo.lock','build.rs','wfwefewfwef V2.png','stride.ico','assets\stride.manifest','assets\stride-icon.rgba','assets\stride-icon.js','assets\lens-icons.js','assets\vendor\zxcvbn-4.4.2.js','assets\vendor\zxcvbn-LICENSE.txt')
            $sourcePaths+=@(Get-ChildItem -LiteralPath 'src' -File | Where-Object Extension -In '.rs','.js','.html','.css','.json' | ForEach-Object {'src\'+$_.Name})
            $sourceHashes=@($sourcePaths|ForEach-Object { [pscustomobject]@{Path=$_;SHA256=(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash} })
            $info=[ordered]@{Product='Stride';Version=$iconInfo.Version;Architecture=$arch;PEMachine=('0x{0:X4}' -f $machine);ExecutableSHA256=(Get-FileHash -LiteralPath (Join-Path $destination 'Stride.exe') -Algorithm SHA256).Hash;IconSHA256=$iconInfo.SourceHash;EmbeddedIconFrameMatches=$true;ValidationReference='VALIDATION.md';SourceFiles=$sourceHashes}
            $info|ConvertTo-Json -Depth 6|Set-Content -LiteralPath (Join-Path $destination 'BUILD-INFO.json') -Encoding UTF8
            # Package only release-owned files; a user may keep installer work here.
            $packageNames=@('Stride.exe','stride.ico','README.txt','VALIDATION.md','IMPLEMENTATION.md','SECURITY-AUDIT.md','STORAGE-IDENTITY.md','zxcvbn-LICENSE.txt','ICON-VERIFICATION.json','BUILD-INFO.json')
            $packageFiles=@(Get-ChildItem -LiteralPath $destination -File | Where-Object { $_.Name -in $packageNames -or $_.Name -like 'vcruntime140*.dll' })
            $hashes = $packageFiles | Get-FileHash -Algorithm SHA256
            $hashes | ForEach-Object { '{0}  {1}' -f $_.Hash,(Split-Path $_.Path -Leaf) } | Set-Content -LiteralPath (Join-Path $destination 'SHA256SUMS.txt') -Encoding ASCII
            $archive=Join-Path $OutputDirectory ('Stride-'+$iconInfo.Version+'-windows-'+$arch+'.zip')
            $archiveFiles=@($packageFiles.FullName)+(Join-Path $destination 'SHA256SUMS.txt')
            Compress-Archive -LiteralPath $archiveFiles -DestinationPath $archive
            Write-Host "Built and verified $arch at $destination"
        } catch {
            $failures.Add("${arch}: $($_.Exception.Message)")
            Write-Warning $failures[$failures.Count-1]
        }
    }
} finally { Pop-Location }
if ($failures.Count) { throw ($failures -join [Environment]::NewLine) }
Get-ChildItem -LiteralPath $OutputDirectory -Filter 'Stride-*-windows-*.zip' | Get-FileHash -Algorithm SHA256 | ForEach-Object { '{0}  {1}' -f $_.Hash,(Split-Path $_.Path -Leaf) } | Set-Content -LiteralPath (Join-Path $OutputDirectory 'SHA256SUMS.txt') -Encoding ASCII
