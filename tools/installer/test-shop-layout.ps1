#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Fixture,[string]$Game='D:\game\steam\steamapps\common\Sekiro')
$ErrorActionPreference='Stop'
$exe=(Resolve-Path "$PSScriptRoot/../../dist/SpiritJutsu-Setup.exe").Path
$dir=[IO.Directory]::CreateTempSubdirectory('BI layout ').FullName
Write-Host $dir
function Invoke-LayoutSetup($mode,$expected=0) {
    $tool=if($mode -eq 'startup'){"$dir/BI-Setup.exe"}else{$exe}
    $p=Start-Process -FilePath $tool -ArgumentList "$mode ""$dir"" zh" -WindowStyle Hidden -PassThru -Wait -RedirectStandardError "$dir/error.txt"
    if($p.ExitCode -ne $expected){throw "$mode returned $($p.ExitCode) $(Get-Content "$dir/error.txt" -Raw)"}
}
New-Item -ItemType File "$dir/sekiro.exe" | Out-Null
New-Item -ItemType Directory "$dir/mods/menu/hi" | Out-Null
Copy-Item "$Game/oo2core_6_win64.dll" $dir
$layout="$dir/mods/menu/hi/01_common.sblytbnd.dcx"
$texture="$dir/mods/menu/hi/01_common.tpf.dcx"
Copy-Item "$Fixture/01_common.sblytbnd.dcx" $layout
Copy-Item "$Fixture/01_common.tpf.dcx" $texture
$before=(Get-FileHash $layout).Hash
$art=(Get-FileHash $texture).Hash
Invoke-LayoutSetup install
$after=(Get-FileHash $layout).Hash
if($before -eq $after -or (Get-FileHash $texture).Hash -ne $art){throw 'layout or texture mismatch'}
$shop="$dir/mods/menu/03_001_shop.gfx"
$source=[IO.File]::ReadAllBytes("$Game/menu/03_001_shop.gfx")
foreach($i in 0xa8a,0xabc,0xaee){$source[$i]=142}
if(![Linq.Enumerable]::SequenceEqual([byte[]]$source,[IO.File]::ReadAllBytes($shop))){throw 'unexpected shop bytes'}
Invoke-LayoutSetup startup
Copy-Item "$Game/menu/03_001_shop.gfx" $shop -Force
Invoke-LayoutSetup startup 10
if(![Linq.Enumerable]::SequenceEqual([byte[]]$source,[IO.File]::ReadAllBytes($shop))){throw 'reverted shop not repaired'}
Move-Item -LiteralPath $texture -Destination "$dir/saved.dcx"
Invoke-LayoutSetup startup 10
if((Get-FileHash $layout).Hash -ne $before){throw 'other texture retained correction'}
Move-Item -LiteralPath "$dir/saved.dcx" -Destination $texture
Invoke-LayoutSetup startup 10
if((Get-FileHash $layout).Hash -ne $after){throw 'layout not repaired'}
Invoke-LayoutSetup uninstall
if((Get-FileHash $layout).Hash -ne $before -or (Get-FileHash $texture).Hash -ne $art){throw 'uninstall failed'}
Write-Host PASS
if ([IO.Path]::GetDirectoryName($dir) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and
    [IO.Path]::GetFileName($dir).StartsWith('BI layout ')) { Remove-Item -LiteralPath $dir -Recurse -Force }
