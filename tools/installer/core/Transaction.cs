partial class Setup
{
    record Change(string source, string hash);
    readonly Index<Change> changes = new();
    readonly string batch = "BI-backups/" + Guid.NewGuid().ToString("N");
    string Local(string name)
    {
        var path = game;
        foreach (var part in name.Split('/', '\\'))
        {
            Require(part.Length > 0 && part.IndexOfAny(Path.GetInvalidFileNameChars()) < 0 &&
                !part.EndsWith('.') && !part.EndsWith(' '), "Unsafe path: " + name);
            path = Path.Combine(path, part);
            try
            {
                Require(!File.GetAttributes(path).HasFlag(FileAttributes.ReparsePoint), "Redirected path: " + path);
            }
            catch (FileNotFoundException) { }
            catch (DirectoryNotFoundException) { }
        }
        return path;
    }
    static string Digest(string path)
    {
        Require(!Directory.Exists(path), "Expected file: " + path);
        if (!File.Exists(path)) return "-";
        using var stream = File.OpenRead(path);
        return Convert.ToHexString(SHA256.HashData(stream));
    }
    string Observe(string n) => observed.TryGetValue(n, out var h) ? h : observed[n] = Digest(Local(n));
    string Backup(Entry entry)
    {
        if (string.IsNullOrEmpty(entry.before)) return null;
        string path = Local(entry.before);
        Require(Digest(path) == entry.original, "备份缺失或已改变 / Invalid backup: " + path);
        return path;
    }
    static void Copy(string src, string dest)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(dest));
        File.Copy(src, dest, true);
    }
    string Write(string filename, string text)
    {
        string path = Path.Combine(work, filename);
        File.WriteAllText(path, text);
        return path;
    }
    void Queue(string n, string src)
    {
        var hash = src == null ? "-" : Digest(src);
        Require(src == null || hash != "-", "Missing payload: " + src);
        if (Observe(n) != hash) changes[n] = new(src, hash);
    }
    void Install(string n, string src)
    {
        Queue(n, src);
        if (!changes.TryGetValue(n, out var change)) return;
        var old = Observe(n);
        if (!state.files.TryGetValue(n, out var prior) || old != "-" && prior.hash != old)
            prior = new(old, null, old == "-" ? null : batch + "/" + n);
        state.files[n] = prior with { hash = change.hash };
    }
    static IEnumerable<string> Parents(string n)
    {
        while (n.LastIndexOf('/') > 0) yield return n = n[..n.LastIndexOf('/')];
    }
    void Record(IEnumerable<string> names)
    {
        Index<Entry> entries = new();
        foreach (var n in names)
        {
            if (!changes.ContainsKey(n)) continue;
            entries[n] = new(observed[n], changes[n].hash);
            foreach (var dir in Parents(n))
                if (!Directory.Exists(Local(dir))) state.directories[dir] = true;
        }
        if (entries.Count > 0) state.batches[batch] = entries;
    }
    void Publish()
    {
        if (changes.Count == 0) return;
        Index<string> rollback = new();
        Stack<string> done = new();
        var pending = batch + "/.pending/";
        foreach (var (n, c) in changes)
        {
            if (c.source != null)
            {
                Copy(c.source, Local(pending + n));
                Require(Digest(Local(pending + n)) == c.hash, "Staging mismatch: " + n);
                prune.UnionWith(Parents(pending + n).Where(d => d != "BI-backups"));
            }
            if (observed[n] == "-") continue;
            var dest = state.batches.GetValueOrDefault(batch)?.ContainsKey(n) == true
                ? Local(batch + "/" + n) : Path.Combine(work, "rollback", n);
            rollback[n] = dest;
            Copy(Local(n), dest);
            Require(Digest(dest) == observed[n], "Backup mismatch: " + n);
        }
        CheckGame();
        foreach (var (n, h) in observed)
            Require(Digest(Local(n)) == h, "File changed during merge: " + n);
        try
        {
            foreach (var (n, c) in changes)
            {
                var dest = Local(n);
                if (c.source == null) File.Delete(dest);
                else
                {
                    Directory.CreateDirectory(Path.GetDirectoryName(dest));
                    File.Move(Local(pending + n), dest, observed[n] != "-");
                }
                done.Push(n);
            }
        }
        catch (Exception error)
        {
            List<Exception> errors = [error];
            foreach (var n in done) try
                {
                    if (observed[n] == "-") File.Delete(Local(n));
                    else Copy(rollback[n], Local(n));
                }
                catch (Exception failure) { errors.Add(failure); }
            throw new AggregateException("写入失败 / Publish failed", errors);
        }
        foreach (var dir in prune.OrderByDescending(d => d.Length))
        {
            var path = Local(dir);
            if (Directory.Exists(path) && !Directory.EnumerateFileSystemEntries(path).Any()) Directory.Delete(path);
        }
    }
}
