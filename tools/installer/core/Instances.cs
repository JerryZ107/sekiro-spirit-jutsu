partial class Setup
{
    string[] Owned(string d) => Resources.Where(r => state.files.ContainsKey(d + "/" + r)).ToArray();
    static bool Under(string path, string d) => CI.Equals(path, d) || path.StartsWith(d + "/", StringComparison.OrdinalIgnoreCase);
    void FindInstances()
    {
        if (upgrade)
        {
            state.instances = new();
            state.installCount = 0;
            state.archive = [];
            foreach (var d in state.maps.Keys) state.instances[d] = new();
            state.version = 3;
        }
        Index<string> byId = new(), source = new();
        var oldMaps = state.maps;
        var oldInstances = state.instances;
        var oldFiles = new Index<Entry>();
        foreach (var d in oldMaps.Keys)
        {
            candidates[d] = d;
            var item = oldInstances[d];
            Require(Regex.IsMatch(item.id, "^[a-fA-F0-9]{32}$") && byId.TryAdd(item.id, d), "安装身份异常：" + d);
            var owned = Owned(d);
            Require(upgrade || owned.SequenceEqual(item.owned, CI), "文件清单不完整：" + d);
            item.owned = owned;
            foreach (var r in owned) oldFiles[d + "/" + r] = state.files[d + "/" + r];
        }
        candidates.TryAdd(DirectoryName(active), active);
        foreach (var folder in new DirectoryInfo(game).GetDirectories().OrderBy(f => f.Name, CI))
        {
            if (folder.Attributes.HasFlag(FileAttributes.ReparsePoint)) continue;
            var d = folder.Name;
            if (d.Contains("mod", StringComparison.OrdinalIgnoreCase) || File.Exists(Path.Combine(folder.FullName, Marker)))
                candidates.TryAdd(DirectoryName(d), d);
        }
        foreach (var d in candidates.Values)
        {
            var name = d + "/" + Marker;
            if (Observe(name) == "-") continue;
            using var doc = JsonDocument.Parse(File.ReadAllBytes(Local(name)));
            var tag = doc.RootElement;
            var id = tag.GetProperty("id").GetString();
            Require(tag.GetProperty("format").GetString() == "SPIRIT-JUTSU-1" && byId.ContainsKey(id), "无法关联 " + d + " 的魄术标识，请检查原安装日志及备份。");
            source[d] = byId[id];
        }
        foreach (var d in candidates.Values)
        {
            if (source.ContainsKey(d) || !Directory.Exists(Local(d))) continue;
            List<string> exact = [], partialMatches = [];
            foreach (var (old, item) in oldInstances)
            {
                int hits = item.owned.Count(r => Observe(d + "/" + r) == oldFiles[old + "/" + r].hash);
                if (hits > 0 && hits == item.owned.Length && (hits >= 2 || CI.Equals(old, d))) exact.Add(old);
                else if (hits >= 3 || hits > 0 && CI.Equals(old, d)) partialMatches.Add(old);
            }
            if (exact.Contains(d, CI)) source[d] = d;
            else if (exact.Count == 1) source[d] = exact[0];
            else if (exact.Count > 1) throw new InvalidDataException("多个旧备份与 " + d + " 匹配，无法安全判定来源。");
            else if (partialMatches.Contains(d, CI)) source[d] = d;
            else if (upgrade && partialMatches.Count > 0) throw new InvalidDataException("目录 " + d + " 只有部分增量与旧版匹配，无法确定原备份。");
            else if (upgrade && oldInstances.GetValueOrDefault(d)?.owned.Length == 0) source[d] = d;
        }
        // Rebuild from immutable originals so swaps and copies retain their backup paths.
        var dirs = state.directories.Keys.Where(path => oldMaps.Keys.Any(d => Under(path, d))).ToArray();
        foreach (var path in dirs) state.directories.Remove(path);
        foreach (var n in oldFiles.Keys) state.files.Remove(n);
        state.maps = new();
        state.instances = new();
        foreach (var (old, map) in oldMaps)
        {
            var locations = candidates.Values.Where(d => CI.Equals(source.GetValueOrDefault(d), old)).ToList();
            if (locations.Count == 0)
            {
                Require(!source.ContainsKey(old), "原实例 " + old + " 已失联，当前位置由另一实例占用，请先移回原目录。");
                locations.Add(old);
            }
            foreach (var d in locations)
            {
                var original = oldInstances[old];
                var item = d == locations[0] ? original : new Instance { enabled = original.enabled, build = original.build, owned = original.owned };
                if (!CI.Equals(d, old) && !state.archive.Contains(old, CI)) state.archive.Add(old);
                state.instances[d] = item;
                state.maps[d] = map;
                if (source.ContainsKey(d)) present.Add(d);
                foreach (var r in item.owned) state.files[d + "/" + r] = oldFiles[old + "/" + r];
                foreach (var path in dirs.Where(path => Under(path, old))) state.directories[d + path[old.Length..]] = true;
            }
        }
    }
    string Token()
    {
        foreach (var (d, item) in state.instances)
            foreach (var r in item.owned) Observe(d + "/" + r);
        string snapshot = string.Join(@"\n", observed.Keys.Order(CI).Select(n => n + "|" + observed[n]));
        return Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(snapshot)));
    }
    void Show()
    {
        Console.WriteLine($"header|{active}|{state.installCount}|{state.instances.Count}|{build}|{Token()}");
        foreach (var d in candidates.Values)
        {
            var item = state.instances.GetValueOrDefault(d);
            string status = item == null ? "new" : !present.Contains(d) ? "missing" : !item.enabled ? "off" :
                item.owned.Any(r => Observe(d + "/" + r) != state.files[d + "/" + r].hash) ? "changed" :
                item.build != build ? "update" : "on";
            Console.WriteLine($"row|{d}|{status}|{item?.build}|{item?.installs}");
        }
    }
    void Save(string dest = null)
    {
        if (migrate) Queue(Legacy, null);
        state.watchFile = Watch;
        foreach (var (d, item) in state.instances)
        {
            item.owned = Owned(d);
            if (!present.Contains(d) && !CI.Equals(d, dest)) continue;
            var tag = new { format = "SPIRIT-JUTSU-1", item.id, item.enabled };
            Queue(d + "/" + Marker, Write("tag-" + item.id + ".json", JsonSerializer.Serialize(tag) + "\r\n"));
        }
        Queue(State, Write("state.json", JsonSerializer.Serialize(state, Json) + "\r\n"));
    }
    void Remove()
    {
        Require(Env("SNAPSHOT") == "" || Env("SNAPSHOT") == Token(), "文件夹或安装记录发生变化，请重新检测。");
        if (targets.Length == 0)
        {
            Require(mode == "uninstall" && state.instances.Count == 1, "请在 Mod 管理中选择要操作的实例。");
            targets = state.instances.Keys.ToArray();
        }
        foreach (var target in targets)
        {
            Require(state.instances.ContainsKey(target), "没有此实例：" + target);
            string d = candidates[target];
            Require((mode == "forget") != present.Contains(d), "实例状态已改变或目录失联，请重新检测：" + d);
            foreach (var r in Owned(d))
            {
                string n = d + "/" + r;
                var e = state.files[n];
                if (mode != "forget")
                {
                    var h = Observe(n);
                    Require(h == "-" || h == e.hash || h == e.original, "文件已被修改，已停止卸载 / Changed after install: " + n);
                    Queue(n, Backup(e));
                }
                state.files.Remove(n);
            }
            if (!state.archive.Contains(d, CI)) state.archive.Add(d);
            if (mode == "disable") { state.instances[d].enabled = false; continue; }
            if (mode != "forget") Queue(d + "/" + Marker, null);
            state.instances.Remove(d);
            state.maps.Remove(d);
            foreach (var path in state.directories.Keys.Where(path => Under(path, d)).ToArray())
            {
                if (mode != "forget") prune.Add(path);
                state.directories.Remove(path);
            }
        }
        if (state.instances.Count == 0)
        {
            if (migrate) Queue(Legacy, null);
            Uninstall();
            return;
        }
        if (upgrade)
        {
            string[] shared = [Self, Proxy, "version.dll"];
            foreach (var n in shared)
            {
                var h = Observe(n);
                Require(h == "-" || h == state.files.GetValueOrDefault(n)?.hash, "共享文件已改变：" + n);
                Install(n, n == Self ? setup : Path.Combine(work, n));
            }
            Record(shared);
        }
        Save();
    }
    void Uninstall()
    {
        prune.UnionWith(state.directories.Keys);
        foreach (var (id, b) in state.batches) foreach (var (n, e) in b)
        {
            if (e.original == "-") continue;
            string path = id + "/" + n;
            if (Observe(path) == e.original) Queue(path, null);
            prune.UnionWith(Parents(path).Where(p => p != "BI-backups"));
        }
        foreach (var (n, e) in state.files)
        {
            var h = Observe(n);
            if (h == "-")
            {
                if (e.before != null) Queue(n, Backup(e));
            }
            else if (n == Ini && (h != e.hash || state.ini?.partial == true)) UndoIni();
            else if (h == e.hash) Queue(n, Backup(e));
            else if (n == Config) UndoLanguage();
            else Require(n == Focus, "文件已被修改，已停止卸载 / Changed after install: " + n);
        }
        Queue(Watch, null);
        Queue(State, null);
    }
}
