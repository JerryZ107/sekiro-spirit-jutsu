param(
    [Parameter(Mandatory)][string]$Library,
    [Parameter(Mandatory)][string]$InputDir,
    [Parameter(Mandatory)][string]$OutputDir
)
if(Test-Path -LiteralPath $OutputDir){throw 'Use a new output directory'}
$ErrorActionPreference='Stop'
[void][Reflection.Assembly]::LoadFrom($Library)
[void](New-Item -Type Directory -Force -Path $OutputDir)
foreach($file in 'c0000_cmsg.hks','c0000_define.hks','c0000_transition.hks'){
    $src=Join-Path $InputDir $file
    $reader=[LuaDecompilerCore.Utilities.BinaryReaderEx]::new($false,[IO.File]::ReadAllBytes($src))
    $lua=[LuaDecompilerCore.LuaFile]::new($reader)
    $dc=[LuaDecompilerCore.LuaDecompiler]::new([LuaDecompilerCore.DecompilationOptions]::new())
    $result=$dc.DecompileLuaFunction([LuaDecompilerCore.LanguageDecompilers.HksDecompiler]::new(),[LuaDecompilerCore.IR.Function]::new(0),$lua.MainFunction)
    if($result.ErrorMessage){throw $result.ErrorMessage}
    if($result.FunctionsWithWarnings){Write-Warning "$file warnings $($result.FunctionsWithWarnings)"}
    [IO.File]::WriteAllText((Join-Path $OutputDir $file),$result.DecompiledSource)
    Get-FileHash $src
}
