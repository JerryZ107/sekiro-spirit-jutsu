#Requires -Version 7.2
param([string]$Game='D:\game\steam\steamapps\common\Sekiro')
$ErrorActionPreference='Stop'
$Game=(Resolve-Path $Game).Path
$root=(Resolve-Path "$PSScriptRoot/..").Path
function Assert-GameClosed {
    if(Get-Process sekiro,BI-Setup -ErrorAction SilentlyContinue){throw 'Close Sekiro and BI-Setup first'}
}
function Invoke-StartupMerge([string]$Setup) {
    Assert-GameClosed
    $process=Start-Process -FilePath $Setup -ArgumentList "startup `"$Game`" zh" -WindowStyle Hidden -Wait -PassThru
    if($process.ExitCode -notin 0,10,11,12){throw "Startup merge returned $($process.ExitCode). Check $Game/BI-setup.log"}
}
Assert-GameClosed
if(!(Test-Path "$Game/BI-install.json")){throw 'Requires an existing installation'}
Push-Location $root
try {
    cargo build --release --lib
    if($LASTEXITCODE){throw 'Build failed'}
    # Startup reconciles the DLL with the embedded payload. Let the installer own both files and the journal.
    & "$PSScriptRoot/installer/build.ps1" -Game $Game -ReusePayload
    Invoke-StartupMerge "$root/dist/SpiritJutsu-Setup.exe"
    $files=@{'BI-Setup.exe'='dist/SpiritJutsu-Setup.exe';'dinput8.dll'='target/release/sekiro_battle_instinct.dll'}
    Invoke-StartupMerge "$Game/BI-Setup.exe"
    $state=Get-Content "$Game/BI-install.json" -Raw | ConvertFrom-Json -AsHashtable
    foreach($name in $files.Keys){
        $hash=(Get-FileHash $files[$name]).Hash
        $last=$null
        foreach($batch in $state.batches.Values){if($batch[$name]){$last=$batch[$name].hash}}
        if((Get-FileHash "$Game/$name").Hash -ne $hash -or $state.files[$name].hash -ne $hash -or $last -ne $hash){throw "Verification failed: $name"}
        "Verified $name $hash"
    }
} finally { Pop-Location }
