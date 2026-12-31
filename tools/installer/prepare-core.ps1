# Share the standalone patchers' C# codec and localized strings at build time.
$ErrorActionPreference='Stop'
$dir="$PSScriptRoot/../../target/installer-core"
[IO.Directory]::CreateDirectory($dir) | Out-Null
$paper=Get-Content "$PSScriptRoot/../patch_paper_params.ps1" -Raw
$codec=[regex]::Match($paper,'(?ms)^\$cs = @"\r?\n(.+?)^"@').Groups[1].Value
if (!$codec.StartsWith('using System;')) { throw 'Missing paper codec' }
Set-Content "$dir/PaperParams.cs" $codec -Encoding utf8
$script=Get-Content "$PSScriptRoot/../ashina_step/build_native_skills.ps1" -Raw
$start=$script.IndexOf('$previousDescriptions =')
$end=$script.IndexOf('# Resolve a single display ID')
if ($start -lt 0 -or $end -le $start) { throw 'Missing skill messages' }
. ([scriptblock]::Create($script.Substring($start,$end-$start)))
$strings=@{}
foreach ($locale in $passiveText.Keys) {
    foreach ($table in 11,21,25) {
        $strings["$locale/$table"]=@(foreach ($i in 0..4) { Get-SkillText $locale $table $i })
    }
}
foreach ($key in $previousDescriptions.Keys) { $strings["old/$key"]=$previousDescriptions[$key] }
$strings | ConvertTo-Json -Compress | Set-Content "$dir/skills.json" -Encoding utf8
