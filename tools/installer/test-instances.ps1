#Requires -Version 7.2
# Only temporary game trees. Optional previous release exercises its real V2 journal.
param([string]$Game='D:\game\steam\steamapps\common\Sekiro',[string]$Previous)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path "$PSScriptRoot/../../dist/SpiritJutsu-Setup.exe").Path
$dir=[IO.Directory]::CreateTempSubdirectory('BI instances ').FullName
Write-Host $dir
function Check($ok,$what) { if (!$ok) { throw "$what ($dir)" } }
function Run($mode,$targets='',$expected=0,$tool=$exe) {
    if ($mode -eq 'startup') { $tool="$dir/BI-Setup.exe" }
    $p=Start-Process -FilePath $tool -ArgumentList "$mode ""$dir"" zh $targets" -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput "$dir/result.txt" -RedirectStandardError "$dir/error.txt"
    Check ($p.ExitCode -eq $expected) "$mode $targets returned $($p.ExitCode), expected $expected. $(Get-Content "$dir/error.txt" -Raw)"
    Write-Host "OK $mode $targets ($expected)"
}
function Hash($name) { (Get-FileHash -LiteralPath "$dir/$name").Hash }
function Journal { Get-Content -LiteralPath "$dir/BI-install.json" -Raw | ConvertFrom-Json -AsHashtable }
New-Item -ItemType File "$dir/sekiro.exe" | Out-Null
Copy-Item "$Game/oo2core_6_win64.dll" $dir
$param='param/gameparam/gameparam.parambnd.dcx'
[IO.Directory]::CreateDirectory("$dir/mods/param/gameparam") | Out-Null
Copy-Item "$Game/$param" "$dir/mods/$param"
$before=Hash "mods/$param"
'keep me' | Set-Content "$dir/mods/foreign.txt"
if ($Previous) { Run install '' 0 $Previous }
else {
    Run install
    $old=Journal
    $old.version=2
    foreach ($key in 'instances','archive','installCount') { $old.Remove($key) }
    $old | ConvertTo-Json -Depth 12 | Set-Content "$dir/BI-install.json"
    Remove-Item -LiteralPath "$dir/mods/.spirit-jutsu.json"
}
Check ((Journal).version -eq 2) 'missing old journal'
$merged=Hash "mods/$param"
Check ($merged -ne $before) 'missing patch'
Rename-Item -LiteralPath "$dir/mods" -NewName 'Mod 复兴'
Copy-Item -LiteralPath "$dir/Mod 复兴" -Destination "$dir/mods" -Recurse
New-Item -ItemType Directory "$dir/otherMOD" | Out-Null
$journalHash=Hash 'BI-install.json'
Run scan
$result=Get-Content "$dir/result.txt" -Raw
Check ($result.Contains('row|Mod 复兴|update') -and $result.Contains('row|otherMOD|new') -and $result.Contains('header|mods|0|2|')) 'legacy detection'
Check ((Hash 'BI-install.json') -eq $journalHash -and !(Test-Path "$dir/mods/.spirit-jutsu.json")) 'scan changed files'
Run uninstall '' 1
Run uninstall mods
Check ((Hash "mods/$param") -eq $before -and (Hash "Mod 复兴/$param") -eq $merged) 'partial restore'
Check ((Journal).instances.Count -eq 1 -and (Test-Path "$dir/version.dll") -and (Test-Path "$dir/Mod 复兴/.spirit-jutsu.json")) 'missing retained instance'
Check ((Hash 'BI-Setup.exe') -eq (Get-FileHash $exe).Hash) 'startup was not upgraded'
Run startup '' 13
Run startup '' 13
Check ((Hash "mods/$param") -eq $before -and !(Test-Path "$dir/mods/chr")) 'automatic reinstall'
Rename-Item -LiteralPath "$dir/Mod 复兴" -NewName 'Mod 改名'
Copy-Item -LiteralPath "$dir/Mod 改名" -Destination "$dir/modCopy" -Recurse
Run install mods
$j=Journal
Check ($j.instances.Count -eq 3 -and $j.installCount -eq 1 -and $j.instances.modCopy.id -ne $j.instances['Mod 改名'].id) 'duplicate identity'
$shared=@{}
foreach ($n in 'BI-Setup.exe','dinput8.dll','version.dll','BI-data/ids.txt','modengine.ini') { $shared[$n]=Hash $n }
Run disable mods
Run startup '' 13
Check ((Hash "mods/$param") -eq $before -and !(Journal).instances.mods.enabled) 'disable did not restore'
Run install mods
Run startup
Check ((Journal).installCount -eq 2 -and (Journal).instances.Count -eq 3) 'update count or startup'
$watchHash=Hash 'BI-data/watch.txt'
Run uninstall 'mods modCopy'
Check ((Hash 'BI-data/watch.txt') -eq $watchHash) 'removed shared watch list'
foreach ($n in $shared.Keys) { Check ((Hash $n) -eq $shared[$n]) "changed shared $n" }
Check ((Hash "modCopy/$param") -eq $before -and (Hash "Mod 改名/$param") -eq $merged) 'copy rollback'
Run startup '' 13
Rename-Item -LiteralPath "$dir/Mod 改名" -NewName 'temporary'
Run scan
Check ((Get-Content "$dir/result.txt" -Raw).Contains('row|temporary|')) 'marker not found after rename'
# The confirmation token must reject a stale selection, even with an unchanged journal.
$token=((Get-Content "$dir/result.txt" -First 1) -split '\|')[5]
Check ($token -match '^[a-fA-F0-9]{64}$') 'scan token'
$env:BI_MODE='uninstall'
$env:BI_GAME=$dir
$env:BI_SELF=$exe
$env:BI_TARGETS='temporary'
$env:BI_LANG='zh'
$env:BI_SNAPSHOT=$token
$tag=[IO.File]::ReadAllBytes("$dir/temporary/.spirit-jutsu.json")
Add-Content "$dir/temporary/.spirit-jutsu.json" ' '
$work="$dir/test-script"
New-Item -ItemType Directory $work | Out-Null
# Exercise the shipped backend with the UI confirmation token.
$assembly=[Reflection.Assembly]::Load([IO.File]::ReadAllBytes($exe))
$payload=[IO.Compression.ZipArchive]::new($assembly.GetManifestResourceStream("payload"))
try {
    [IO.Compression.ZipFileExtensions]::ExtractToFile($payload.GetEntry('AshinaStep.exe'),"$work/AshinaStep.exe")
} finally { $payload.Dispose() }
function Invoke-ConfirmedRemoval {
    Push-Location $work
    try { & "$work/AshinaStep.exe" --setup }
    finally { Pop-Location }
}
$reason=Invoke-ConfirmedRemoval 2>&1
Check ($LASTEXITCODE -eq 1 -and "$reason" -match '请重新检测') 'accepted stale selection'
[IO.File]::WriteAllBytes("$dir/temporary/.spirit-jutsu.json",$tag)
# Move out of the search area. Keep the old registration until explicitly forgotten.
Move-Item -LiteralPath "$dir/temporary" -Destination "$work/temporary"
Run scan
Check ((Get-Content "$dir/result.txt" -Raw).Contains('row|Mod 改名|missing')) 'lost instance discarded'
Run uninstall '"Mod 改名"' 1
Check (Test-Path "$dir/dinput8.dll") 'removed shared loader for missing instance'
Move-Item -LiteralPath "$work/temporary" -Destination "$dir/temporary"
Invoke-ConfirmedRemoval
Check ($LASTEXITCODE -eq 0) 'valid selection rejected'
Check ((Hash "temporary/$param") -eq $before -and (Test-Path "$dir/temporary/foreign.txt")) 'final rollback'
foreach ($n in 'BI-Setup.exe','BI-install.json','version.dll','dinput8.dll','BI-data','BI-backups') { Check (!(Test-Path "$dir/$n")) "residue $n" }
Write-Host 'PASS'
if ([IO.Path]::GetDirectoryName($dir) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and
    [IO.Path]::GetFileName($dir).StartsWith('BI instances ')) { Remove-Item -LiteralPath $dir -Recurse -Force }
