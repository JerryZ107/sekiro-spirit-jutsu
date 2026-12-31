extern alias legacy;
using legacy::SoulsFormats;
using System.Collections;

sealed partial class Skills(string tree, string work)
{
    const string ParamPath = "param/gameparam/gameparam.parambnd.dcx";
    const DCX.Type Format = DCX.Type.DCX_DFLT_11000_44_9;
    readonly int[] defaults = [675000, 676000, 660900, 661000, 661100], skills = [680, 690, 606, 607, 608],
        icons = [411000, 411000, 650000, 660200, 660800], sort = [6170, 6180, 8240, 8250, 8260], ids = new int[5];
    readonly Dictionary<string, string[]> strings = JsonSerializer.Deserialize<Dictionary<string, string[]>>(
        typeof(Skills).Assembly.GetManifestResourceStream("skills.json"));
    readonly Dictionary<string, BND4> messages = new();
    readonly Dictionary<int, List<(string lang, int table, string text)>> texts = new();
    string current = ParamPath;
    BND4 binder;
    static void Check(bool ok, string why)
    {
        if (!ok) throw new InvalidDataException(why);
    }
    static void Verify(byte[] a, byte[] b, string label) => Check(a.SequenceEqual(b), "Round trip failed: " + label);
    public Mapping Apply(Mapping preferred, List<string> others)
    {
        try
        {
            binder = BND4.Read(Path.Combine(tree, ParamPath));
            foreach (var lang in new[] { "zhocn", "engus", "jpnjp", "thath", "zhotw" })
            {
                current = $"msg/{lang}/item.msgbnd.dcx";
                string file = Path.Combine(tree, current);
                if (!File.Exists(file)) continue;
                var b = messages[lang] = BND4.Read(file);
                foreach (int table in new[] { 11, 21, 25 })
                {
                    var f = FMG.Read(b.Files.Single(x => x.ID == table).Bytes);
                    foreach (var line in f.Entries)
                    {
                        texts.TryAdd(line.ID, new());
                        texts[line.ID].Add((lang, table, line.Text));
                    }
                }
            }
            current = ParamPath;
            var sp = Table("SkillParam");
            var wp = Table("EquipParamWeapon");
            Allocate(sp, wp, preferred);
            bool dirty = Update("SkillParam", sp, true);
            dirty |= Update("EquipParamWeapon", wp, false);
            if (dirty) Save(binder);
            Events(others);
            foreach (var (lang, b) in messages)
            {
                current = $"msg/{lang}/item.msgbnd.dcx";
                if (UpdateText(lang, b)) Save(b);
            }
            return new(ids, skills);
        }
        catch (Exception ex) { throw new InvalidDataException(current + ": " + ex.Message, ex); }
    }
    void Save(BND4 b)
    {
        var bytes = b.Write(Format);
        Verify(b.Write(DCX.Type.None), BND4.Read(bytes).Write(DCX.Type.None), current);
        File.WriteAllBytes(Path.Combine(tree, current), bytes);
    }
    BinderFile Member(string name) => binder.Files.Single(f => f.Name.EndsWith("\\" + name + ".param", StringComparison.OrdinalIgnoreCase));
    PARAM Table(string name)
    {
        var p = PARAM.Read(Member(name).Bytes);
        p.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(work, name + ".xml")));
        return p;
    }
    static int Value(PARAM.Row row, string key) => Convert.ToInt32(row[key].Value);
    static bool Matches(PARAM.Row row, PARAM.Row donor, Dictionary<string, int> fields)
    {
        if (row == null) return true;
        foreach (var cell in donor.Cells)
        {
            string key = cell.Def.InternalName;
            if (fields.TryGetValue(key, out var want))
            {
                if (Value(row, key) != want) return false;
            }
            else if (!StructuralComparisons.StructuralEqualityComparer.Equals(row[key].Value, cell.Value)) return false;
        }
        return true;
    }
    Dictionary<string, int> WeaponFields(PARAM p, int i) => new()
    {
        ["sortId"] = sort[i],
        ["iconId"] = Value(p[icons[i]], "iconId"),
        ["actionUnlockParamId"] = i < 2 ? -1 : 0,
        ["resourceItemA"] = 0,
        ["isNoticeDialog"] = i == 4 ? 1 : 0,
        ["isNoticeLog"] = i == 4 ? 1 : 0
    };
    static Dictionary<string, int> SkillFields(int id, int i)
    {
        Dictionary<string, int> fields = new() { ["virtualWeaponId"] = id, ["acquireWeaponId"] = -1 };
        if (i >= 2) fields["spEffect1"] = fields["spEffect2"] = fields["spEffect3"] = -1;
        return fields;
    }
    bool Compatible(string lang, int table, int i, string text) => text == strings[$"{lang}/{table}"][i] ||
        lang == "zhocn" && table != 11 && strings.GetValueOrDefault("old/" + defaults[i])?.Contains(text) == true;
    void Allocate(PARAM sp, PARAM wp, Mapping preferred)
    {
        var refs = sp.Rows.ToLookup(row => Value(row, "virtualWeaponId"));
        for (int i = 0; i < 5; i++)
        {
            int id = preferred?.display[i] ?? defaults[i];
            var fields = WeaponFields(wp, i);
            for (int n = 0; ; n++)
            {
                Check(n <= 500, "No free display ID for " + i);
                var rows = refs[id].ToArray();
                if (!ids.Take(i).Contains(id) && Matches(wp[id], wp[i < 2 ? 674000 : 660300], fields)
                    && (!texts.TryGetValue(id, out var list) || list.All(t => Compatible(t.lang, t.table, i, t.text)))
                    && (rows.Length == 0 || rows.Length == 1 && Matches(rows[0], sp[i < 2 ? 670 : 605], SkillFields(id, i)))) break;
                id = 680000 + 100 * (i + 5 * n);
            }
            ids[i] = id;
            int skill = refs[id].FirstOrDefault()?.ID ?? preferred?.skills[i] ?? skills[i];
            for (int n = 0; !refs[id].Any() && (sp[skill] != null || skills.Take(i).Contains(skill)); n++)
            {
                Check(n <= 6000, "No free skill ID for " + i);
                skill = 1000 + i + 5 * n;
            }
            skills[i] = skill;
        }
    }
    bool Update(string name, PARAM p, bool skill)
    {
        byte[] before = p.Write();
        List<int> added = [];
        if (skill)
        {
            Check(Value(p[670], "virtualWeaponId") == 674000 && Value(p[670], "menuPageNo") == -1, "Unsupported skill layout");
            Check(Value(p[660], "virtualWeaponId") == 673000 && Value(p[660], "acquireWeaponId") == 6100, "Unexpected One Mind skill");
            Check(Value(p[605], "virtualWeaponId") == 660300 && Value(p[605], "menuPageNo") == -1, "Unsupported passive layout");
            Check(!p.Rows.Any(r => !skills.Contains(r.ID) && ids.Contains(Value(r, "virtualWeaponId"))), "Skill display ID in use");
        }
        for (int i = 0; i < 5; i++)
        {
            int id = skill ? skills[i] : ids[i];
            var donor = p[skill ? (i < 2 ? 670 : 605) : (i < 2 ? 674000 : 660300)];
            if (!skill) Check(Value(donor, "weaponCategory") == (i < 2 ? 1 : 3), "Weapon category conflict");
            var fields = skill ? SkillFields(ids[i], i) : WeaponFields(p, i);
            if (p[id] != null)
            {
                Check(Matches(p[id], donor, fields), "Row conflict " + id);
                continue;
            }
            var row = new PARAM.Row(id, "", p.AppliedParamdef);
            for (int j = 0; j < row.Cells.Count; j++) row.Cells[j].Value = donor.Cells[j].Value;
            foreach (var (key, value) in fields) row[key].Value = value;
            int at = p.Rows.FindIndex(r => r.ID >= id);
            p.Rows.Insert(at < 0 ? p.Rows.Count : at, row);
            added.Add(id);
        }
        if (added.Count == 0) return false;
        var bytes = Member(name).Bytes = p.Write();
        var check = Table(name);
        Verify(bytes, check.Write(), name);
        foreach (int id in added) Check(check.Rows.Remove(check[id]), "Missing row " + id);
        Verify(before, check.Write(), name + " original rows");
        return true;
    }
    bool UpdateText(string lang, BND4 b)
    {
        bool dirty = false;
        foreach (int table in new[] { 11, 21, 25 })
        {
            var file = b.Files.Single(x => x.ID == table);
            var t = FMG.Read(file.Bytes);
            byte[] before = t.Write();
            List<int> added = [];
            Dictionary<int, string> replaced = new();
            for (int i = 0; i < 5; i++)
            {
                int id = ids[i];
                string text = strings[$"{lang}/{table}"][i];
                if (t.Entries.Any(e => e.ID == id))
                {
                    if (t[id] == text) continue;
                    Check(Compatible(lang, table, i, t[id]), "Text ID conflict " + id);
                    replaced[id] = t[id];
                }
                else added.Add(id);
                t[id] = text;
            }
            if (added.Count + replaced.Count == 0) continue;
            dirty = true;
            file.Bytes = t.Write();
            var check = FMG.Read(file.Bytes);
            foreach (var id in added.Concat(replaced.Keys)) Check(check[id] == t[id], "Missing text " + id);
            foreach (var (id, old) in replaced) check[id] = old;
            check.Entries.RemoveAll(e => added.Contains(e.ID));
            Verify(before, check.Write(), current + " original text");
        }
        return dirty;
    }
}
