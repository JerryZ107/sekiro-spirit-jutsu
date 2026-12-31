using static PaperParams;

partial class Setup
{
    static void PatchPaper(string path, string config)
    {
        int initial = 30, cap = 30, bonus = 10, count = 5, temp = 15;
        int? drift = null;
        bool enabled = true;
        foreach (var line in File.ReadLines(config))
        {
            var toggle = Regex.Match(line, @"(?i)^\s*#*\s*(纸人上限功能|paper cap fix)\s*[:：](.*)$");
            if (toggle.Success) enabled = Regex.IsMatch(toggle.Groups[2].Value.Trim(), @"(?i)^(开|(?:1|on|true|yes|是)$)");
            var m = Regex.Match(line.TrimStart('#', ' ').Trim(), @"^([^:]+):\s*(-?\d+)");
            if (!m.Success) continue;
            int Value() => int.Parse(m.Groups[2].Value);
            switch (m.Groups[1].Value)
            {
                case "初始纸人": case "initial paper": initial = Value(); break;
                case "纸人初始上限": case "纸人基础上限": case "paper initial cap": case "paper base cap": cap = Value(); break;
                case "技能增加上限": case "每个上限技能加成": case "per skill bonus": bonus = Value(); break;
                case "上限技能数": case "skill count": count = Value(); break;
                case "纸人漂流": case "纸人漂流上限": case "drift": case "drift cap": temp = Value(); break;
                case "纸人漂流数量": case "drift amount": drift = Value(); break;
            }
        }
        if (!enabled) return;
        var orig = File.ReadAllBytes(path);
        var data = Expand(orig);
        var before = SHA256.HashData(data);
        var entries = Entries(data);
        var goods = Find(entries, "EquipParamGoods.param");
        var res = Find(entries, "ResourceItemParam.param");
        Require(goods != null && res != null, "Missing paper parameters: " + Param);
        var rows = RowOffsets(data, goods.Start, goods.Size);
        if (rows.TryGetValue(1000, out var row)) W16(data, row + 0x36, cap);
        if (rows.TryGetValue(1001, out row)) W16(data, row + 0x36, temp);
        if (rows.TryGetValue(3800, out row)) W16(data, row + 0x8C, drift ?? temp);
        int offset = FindRowByGoods(data, res.Start, res.Size, 1000);
        if (offset >= 0)
        {
            int max = checked(cap + bonus * count);
            W32(data, offset + 0x10, checked((uint)initial));
            WF32(data, offset + 0x14, cap / 4f);
            WF32(data, offset + 0x18, max / 4f);
            WF32(data, offset + 0x1C, count);
            WF32(data, offset + 0x20, max);
        }
        if (before.SequenceEqual(SHA256.HashData(data))) return;
        var packed = Pack(orig, data);
        Require(Expand(packed).SequenceEqual(data), "Paper PARAM round trip failed");
        File.WriteAllBytes(path, packed);
    }
}
