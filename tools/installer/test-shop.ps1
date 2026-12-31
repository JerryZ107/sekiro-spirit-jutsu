# Run against a previous installer capable of applying the atlas workaround.
param([Parameter(Mandatory)][string]$Previous,[string]$Game='D:\game\steam\steamapps\common\Sekiro')
$ErrorActionPreference='Stop'
$exe=(Resolve-Path "$PSScriptRoot/../../dist/SpiritJutsu-Setup.exe").Path
$dir=[IO.Directory]::CreateTempSubdirectory('BI shop ').FullName
Write-Host $dir
function Invoke-ShopSetup($tool,$mode,$expected=0) {
    $p=Start-Process -FilePath $tool -ArgumentList "$mode ""$dir"" zh" -WindowStyle Hidden -PassThru -Wait -RedirectStandardError "$dir/error.txt"
    if($p.ExitCode -ne $expected){throw "$mode returned $($p.ExitCode) $(Get-Content "$dir/error.txt" -Raw)"}
}
New-Item -ItemType File "$dir/sekiro.exe" | Out-Null
New-Item -ItemType Directory "$dir/menu/hi","$dir/mods/menu/hi" | Out-Null
Copy-Item "$Game/oo2core_6_win64.dll" $dir
Copy-Item "$Game/menu/hi/01_common.*.dcx" "$dir/menu/hi"
Copy-Item "$Game/menu/hi/01_common.sblytbnd.dcx" "$dir/mods/menu/hi"
New-Item -ItemType File "$dir/mods/bi_tab_atlas.enable" | Out-Null
$layout="$dir/mods/menu/hi/01_common.sblytbnd.dcx"
$texture="$dir/mods/menu/hi/01_common.tpf.dcx"
$before=(Get-FileHash $layout).Hash
Invoke-ShopSetup $Previous install
if(!(Test-Path $texture) -or (Get-FileHash $layout).Hash -eq $before){throw 'Previous installer did not relocate icons'}
$shop="$dir/mods/menu/03_001_shop.gfx"
$bytes=[IO.File]::ReadAllBytes("$Game/menu/03_001_shop.gfx")
$bytes[0xa8a]=142
[IO.File]::WriteAllBytes($shop,$bytes)
Invoke-ShopSetup $exe install
if((Test-Path $texture) -or (Get-FileHash $layout).Hash -ne $before){throw 'Legacy atlas not restored'}
if((Get-FileHash $shop).Hash -ne '0E968EF9AD521A18F6C66DCB6984AA640CD6E0AC985C256FE0BE459C34D1114E'){throw 'shop merge'}
Invoke-ShopSetup $exe scan
Invoke-ShopSetup "$dir/BI-Setup.exe" startup
New-Item -ItemType File "$dir/mods/disable_bi_tab_atlas.enable" | Out-Null
Invoke-ShopSetup "$dir/BI-Setup.exe" startup 10
if(![Linq.Enumerable]::SequenceEqual([byte[]]$bytes,[IO.File]::ReadAllBytes($shop))){throw 'foreign shop not restored'}
Remove-Item -LiteralPath "$dir/mods/disable_bi_tab_atlas.enable"
Invoke-ShopSetup "$dir/BI-Setup.exe" startup 10
Invoke-ShopSetup $exe uninstall
if((Get-FileHash $layout).Hash -ne $before -or ![Linq.Enumerable]::SequenceEqual([byte[]]$bytes,[IO.File]::ReadAllBytes($shop))){throw 'uninstall failed'}
Write-Host 'PASS'
if ([IO.Path]::GetDirectoryName($dir) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and
    [IO.Path]::GetFileName($dir).StartsWith('BI shop ')) { Remove-Item -LiteralPath $dir -Recurse -Force }
