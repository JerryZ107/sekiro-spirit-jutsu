# A directory is a location, not an identity. Backups keep their immutable
# batch paths even if an instance moves or two instances share the same input.
$marker='.spirit-jutsu.json'
$resourcesList=$actions+$native+$menus
$candidates=[ordered]@{}
$present=@{}
$buildId=(Digest $setup).Substring(0,10)
$finalRemoval=$false
$prunable=@()

function Check-Directory([string]$dir) {
    if (!$dir -or $dir -match '^(BI-data|BI-backups)(/|$)|[\\\x00-\x1f]') { throw "非法 Mod 目录：$dir" }
    LocalPath $dir | Out-Null
}
function New-Instance {
    return [ordered]@{id=[guid]::NewGuid().ToString('N'); enabled=$true; installs=0; build='旧版'}
}
function Copy-Record($value) {
    return ($value | ConvertTo-Json -Depth 12 -Compress | ConvertFrom-Json -AsHashtable)
}
function Find-Instances {
    if ($upgrade) {
        $state.instances=[ordered]@{}
        $state.installCount=0
        $state.archive=@()
        foreach ($d in $state.maps.Keys) { $state.instances[$d]=New-Instance }
        $state.version=3
    }
    $byId=@{}
    $originals=@{}
    foreach ($d in $state.maps.Keys) {
        Check-Directory $d
        $candidates[$d]=$d
        $item=$state.instances[$d]
        if ($item.id -notmatch '^[a-f0-9]{32}$' -or $byId[$item.id] -or $item.enabled -isnot [bool]) { throw "安装身份异常：$d" }
        $byId[$item.id]=$d
        $files=[ordered]@{}
        foreach ($rel in $resourcesList) {
            if ($state.files["$d/$rel"]) { $files[$rel]=$state.files["$d/$rel"] }
        }
        if (!$upgrade -and ($files.Keys -join '|') -ne ($item.owned -join '|')) { throw "文件清单不完整：$d" }
        $originals[$d]=@{files=$files; map=$state.maps[$d]; instance=$item}
    }
    Check-Directory $active
    if (!$candidates.Contains($active)) { $candidates[$active]=$active }
    foreach ($folder in Get-ChildItem -LiteralPath $game -Directory -Force) {
        if ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
        $d=$folder.Name
        if ($d -match 'mod' -or [IO.File]::Exists("$($folder.FullName)/$marker")) {
            Check-Directory $d
            if (!$candidates.Contains($d)) { $candidates[$d]=$d }
        }
    }

    # Resolve markers first, then verify older installs using multiple independent files.
    $source=@{}
    foreach ($d in $candidates.Values) {
        if ((Observe "$d/$marker") -eq '-') { continue }
        $tag=Get-Content -LiteralPath (LocalPath "$d/$marker") -Raw | ConvertFrom-Json -AsHashtable
        if ($tag.format -ne 'SPIRIT-JUTSU-1' -or !$tag.id -or !$byId[$tag.id]) {
            throw "无法关联 $d 的魄术标识，请检查原安装日志及备份。"
        }
        $source[$d]=$byId[$tag.id]
    }
    foreach ($d in $candidates.Values) {
        if ($source[$d] -or ![IO.Directory]::Exists((LocalPath $d))) { continue }
        $exact=@()
        $partial=@()
        foreach ($old in $originals.Keys) {
            $files=$originals[$old].files
            $hits=0
            foreach ($rel in $files.Keys) {
                if ((Observe "$d/$rel") -eq $files[$rel].hash) { $hits++ }
            }
            if ($hits -gt 0 -and $hits -eq $files.Count -and ($hits -ge 2 -or $old -eq $d)) { $exact+=$old }
            elseif ($hits -ge 3 -or ($hits -gt 0 -and $old -eq $d)) { $partial+=$old }
        }
        if ($d -in $exact) { $source[$d]=$d }
        elseif ($exact.Count -eq 1) { $source[$d]=$exact[0] }
        elseif ($exact.Count -gt 1) { throw "多个旧备份与 $d 匹配，无法安全判定来源。" }
        elseif ($d -in $partial) { $source[$d]=$d }
        elseif ($partial.Count -and $upgrade) {
            throw "目录 $d 只有部分增量与旧版匹配，无法确定原备份。请核对原目录和备份后重试。"
        }
        elseif ($upgrade -and $originals[$d] -and !$originals[$d].files.Count) { $source[$d]=$d }
    }

    # Build a fresh index so A/B swaps cannot overwrite either source.
    $stateOrder=@($state.maps.Keys)
    $oldDirs=@($state.directories.Keys)
    $movedDirs=@{}
    foreach ($old in $originals.Keys) {
        foreach ($rel in $originals[$old].files.Keys) { $state.files.Remove("$old/$rel") }
        $state.maps.Remove($old)
        $state.instances.Remove($old)
        foreach ($path in $oldDirs) {
            if ($path -eq $old -or $path.StartsWith("$old/",[StringComparison]::OrdinalIgnoreCase)) {
                $movedDirs[$path]=$old
                $state.directories.Remove($path)
            }
        }
    }
    foreach ($old in $stateOrder) {
        $locations=@($candidates.Values | Where-Object { $source[$_] -eq $old })
        if (!$locations.Count) {
            if ($source[$old]) { throw "原实例 $old 已失联，当前位置由另一实例占用，请先移回原目录。" }
            $locations=@($old)
        }
        $first=$true
        foreach ($d in $locations) {
            $original=$originals[$old]
            $item=Copy-Record $original.instance
            if (!$first) { $item.id=[guid]::NewGuid().ToString('N'); $item.installs=0 }
            $first=$false
            if ($old -ne $d -and $old -notin $state.archive) { $state.archive+=@($old) }
            $state.instances[$d]=$item
            $state.maps[$d]=$original.map
            $present[$d]=[bool]$source[$d]
            foreach ($rel in $original.files.Keys) { $state.files["$d/$rel"]=Copy-Record $original.files[$rel] }
            foreach ($path in $movedDirs.Keys) {
                if ($movedDirs[$path] -eq $old) { $state.directories[$d+$path.Substring($old.Length)]=$true }
            }
        }
    }
}
# Re-scan under the installer mutex after the confirmation dialog closes.
function Scan-Token {
    foreach ($d in $state.instances.Keys) {
        foreach ($rel in $resourcesList) {
            if ($state.files["$d/$rel"]) { Observe "$d/$rel" | Out-Null }
        }
    }
    $snapshot=foreach ($name in ($observed.Keys | Sort-Object)) { "$name|$($observed[$name])" }
    $bytes=[Text.Encoding]::UTF8.GetBytes(($snapshot -join "\n"))
    return [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes))
}
function Show-Instances {
    "header|$active|$($state.installCount)|$($state.instances.Count)|$buildId|$(Scan-Token)"
    foreach ($d in $candidates.Values) {
        $item=$state.instances[$d]
        $status=if (!$item) { 'new' }
            elseif (!$present[$d]) { 'missing' }
            elseif (!$item.enabled) { 'off' }
            elseif (@($resourcesList | Where-Object { $state.files["$d/$_"] -and (Observe "$d/$_") -ne $state.files["$d/$_"].hash }).Count) { 'changed' }
            elseif ($item.build -ne $buildId) { 'update' }
            else { 'on' }
        "row|$d|$status|$($item.build)|$($item.installs)"
    }
}
function Save-Instances {
    if ($migrate) { Queue $legacyState $null }
    $state.watchFile=$watchName
    foreach ($d in $state.instances.Keys) {
        $item=$state.instances[$d]
        $item.owned=@($resourcesList | Where-Object { $state.files["$d/$_"] })
        if (!$present[$d] -and $d -ne $script:activeMods) { continue }
        $tag=[ordered]@{format='SPIRIT-JUTSU-1'; id=$item.id; enabled=$item.enabled}
        $file="$work/tag-$($item.id).json"
        $tag | ConvertTo-Json -Compress | Set-Content -LiteralPath $file
        Queue "$d/$marker" $file
    }
    $state | ConvertTo-Json -Depth 12 -Compress | Set-Content -LiteralPath "$work/state.json"
    Queue $stateName "$work/state.json"
}

function Remove-Instances {
    if ($env:BI_SNAPSHOT -and (Scan-Token) -ne $env:BI_SNAPSHOT) { throw '文件夹或安装记录发生变化，请重新检测。' }
    if (!$targets.Count) {
        if ($mode -ne 'uninstall' -or $state.instances.Count -ne 1) { throw '请在 Mod 管理中选择要操作的实例。' }
        $targets=@($state.instances.Keys)
    }
    foreach ($d in $targets) {
        if (!$state.instances[$d]) { throw "没有此实例：$d" }
        if (($mode -eq 'forget') -eq [bool]$present[$d]) { throw "实例状态已改变或目录失联，请重新检测：$d" }
        foreach ($rel in $resourcesList) {
            $name="$d/$rel"
            $record=$state.files[$name]
            if (!$record) { continue }
            if ($mode -ne 'forget') {
                $hash=Observe $name
                if ($hash -ne '-' -and $hash -ne $record.hash -and $hash -ne $record.original) {
                    throw "文件已被修改，已停止卸载 / Changed after install: $name"
                }
                Queue $name (BackupSource $record)
            }
            $state.files.Remove($name)
        }
        if ($d -notin $state.archive) { $state.archive+=@($d) }
        if ($mode -eq 'disable') { $state.instances[$d].enabled=$false; continue }
        if ($mode -ne 'forget') { Queue "$d/$marker" $null }
        $state.instances.Remove($d)
        $state.maps.Remove($d)
        foreach ($path in @($state.directories.Keys)) {
            if ($path -eq $d -or $path.StartsWith("$d/",[StringComparison]::OrdinalIgnoreCase)) {
                if ($mode -ne 'forget') { $script:prunable+=$path }
                $state.directories.Remove($path)
            }
        }
    }
    if (!$state.instances.Count) {
        $script:finalRemoval=$true
        foreach ($path in $script:prunable) { $state.directories[$path]=$true }
        if ($migrate) { Queue $legacyState $null }
        Uninstall
        return
    }
    # Older startup binaries don't understand the allowlist. Upgrade those
    # binaries atomically on the first partial removal, preserving their inputs.
    if ($upgrade) {
        foreach ($name in 'BI-Setup.exe','dinput8.dll','version.dll') {
            $hash=Observe $name
            if ($hash -ne '-' -and $hash -ne $state.files[$name].hash) { throw "共享文件已改变：$name" }
            $file=if ($name -eq 'BI-Setup.exe') { $setup } else { "$work/$name" }
            InstallFile $name $file
        }
        $entries=[ordered]@{}
        foreach ($name in 'BI-Setup.exe','dinput8.dll','version.dll') {
            if ($changes.Contains($name)) { $entries[$name]=@{original=$observed[$name]; hash=$changes[$name].hash} }
        }
        if ($entries.Count) { $state.batches[$batch]=$entries }
    }
    # The changed journal hash invalidates the existing shared watch list.
    Save-Instances
}
