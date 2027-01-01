#Requires -Version 7.2
# Compare a real previous V3 installation with a new build, then restore the fixture.
param(
    [Parameter(Mandatory)][string]$Previous,
    [string]$CameraStage,
    [string]$Setup="$PSScriptRoot/../../dist/SpiritJutsu-Setup.exe",
    [string]$Game='D:\game\steam\steamapps\common\Sekiro'
)
$ErrorActionPreference='Stop'
$Previous=(Resolve-Path -LiteralPath $Previous).Path
$Setup=(Resolve-Path -LiteralPath $Setup).Path
$dir=[IO.Directory]::CreateTempSubdirectory('BI upgrade ').FullName
Write-Host $dir
function Invoke-Fixture($exe,$mode,$code=0) {
    $proc=Start-Process -FilePath $exe -ArgumentList "$mode ""$dir"" zh" -WorkingDirectory $dir -WindowStyle Hidden -Wait -PassThru -RedirectStandardError "$dir/error.txt"
    if ($proc.ExitCode -ne $code) { throw "$mode returned $($proc.ExitCode) $(Get-Content "$dir/error.txt" -Raw)" }
}
function Read-Journal { Get-Content "$dir/BI-install.json" -Raw | ConvertFrom-Json -AsHashtable }
function Get-Digest($file) { (Get-FileHash -LiteralPath $file).Hash }
New-Item -ItemType File "$dir/sekiro.exe" | Out-Null
Copy-Item "$Game/oo2core_6_win64.dll" $dir
$cfg="$dir/battle_instinct.cfg"
'# ui language: zh','# 初始纸人: 21','# 纸人基础上限: 38','# 每个上限技能加成: 6','# 纸人漂流: 19','# 纸人漂流数量: 17' | Set-Content $cfg
$original=Get-Digest $cfg
Invoke-Fixture $Previous install
$old=Read-Journal
if ($old.version -ne 3) { throw 'Expected a V3 fixture' }
$expected=@{}
foreach ($name in $old.files.Keys) {
    if ($name.StartsWith('mods/') -or $name -eq 'BI-data/ids.txt') { $expected[$name]=Get-Digest "$dir/$name" }
}
if ($expected.Count -lt 10) { throw 'Missing reference resources' }
if ($CameraStage) {
    # Compare the upgraded script to a guarded migration of the prior install.
    # Every other resource must remain byte-identical.
    $tree="$dir/camera-reference"
    $script='action/script/c0000_transition.hks'
    foreach ($rel in $script,'menu/02_200_mainmenu.gfx','menu/02_202_equipweaponselect.gfx') {
        [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName("$tree/$rel")) | Out-Null
        Copy-Item -LiteralPath "$dir/mods/$rel" -Destination "$tree/$rel"
    }
    & $CameraStage $tree
    if ($LASTEXITCODE) { throw 'Reference migration failed' }
    $body=Get-Content "$tree/$script" -Raw
    if ($body.Contains('-- BI pseudo-lock') -or !$body.Contains('-- BI direction sample step') -or
        !$body.Contains('-- BI direction sample jump') -or !$body.Contains('and (env(1108, 23) <= 0 or env(1108, 22) > 0)')) {
        throw 'Missing native movement or wall dispatch'
    }
    $expected["mods/$script"]=Get-Digest "$tree/$script"
}
$path=$env:PATH
$runtime=$env:DOTNET_ROOT
try {
    $env:PATH="$env:WINDIR\System32;$env:WINDIR"
    $env:DOTNET_ROOT="$dir/absent"
    Invoke-Fixture $Setup install
    $new=Read-Journal
    if ((Get-Digest "$dir/BI-Setup.exe") -ne (Get-Digest $Setup) -or $new.instances.mods.id -ne $old.instances.mods.id -or
        $new.installCount -ne $old.installCount+1) { throw 'Upgrade lost instance identity or count' }
    foreach ($name in $expected.Keys) {
        if ((Get-Digest "$dir/$name") -ne $expected[$name]) { throw "Output differs: $name" }
    }
    Write-Host "Identical outputs: $($expected.Count)"
    Add-Content $cfg '# 纸人上限功能: 关'
    Invoke-Fixture "$dir/BI-Setup.exe" startup 10
    Invoke-Fixture "$dir/BI-Setup.exe" startup
    Add-Content $cfg '# 纸人上限功能: 开'
    Invoke-Fixture "$dir/BI-Setup.exe" startup 10
    $param='mods/param/gameparam/gameparam.parambnd.dcx'
    if ((Get-Digest "$dir/$param") -ne $expected[$param]) { throw 'Paper settings did not round trip' }
    Invoke-Fixture $Setup uninstall
    foreach ($name in 'BI-Setup.exe','BI-data','BI-install.json','BI-backups','mods','version.dll','dinput8.dll') {
        if (Test-Path -LiteralPath "$dir/$name") { throw "Residue: $name" }
    }
    if (!(Test-Path $cfg) -or (Get-Digest $cfg) -eq $original) { throw 'Personal settings lost' }
} finally {
    $env:PATH=$path
    $env:DOTNET_ROOT=$runtime
}
if ([IO.Path]::GetDirectoryName($dir) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and
    [IO.Path]::GetFileName($dir).StartsWith('BI upgrade ')) { Remove-Item -LiteralPath $dir -Recurse -Force }
Write-Host 'PASS'
