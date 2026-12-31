extern alias legacy;
using legacy::SoulsFormats;
using Event = legacy::SoulsFormats.EMEVD.Event;

sealed partial class Skills
{
    static byte[] Words(params int[] words)
    {
        var data = new byte[words.Length * 4];
        Buffer.BlockCopy(words, 0, data, 0, data.Length);
        return data;
    }
    static void Add(Event target, int bank, int index, params int[] words) =>
        target.Instructions.Add(new EMEVD.Instruction(bank, index, Words(words)));
    static string Signature(Event e)
    {
        Check(e.Parameters.Count == 0 && string.IsNullOrEmpty(e.Name) && e.RestBehavior == default, "Custom event " + e.ID);
        Check(e.Instructions.All(x => x.Layer == null), "Custom event layer");
        var text = string.Join(":", e.Instructions.Select(x => $"{x.Bank}.{x.ID}." + Convert.ToHexString(x.ArgData)));
        return Convert.ToHexString(SHA256.HashData(Encoding.ASCII.GetBytes(text)));
    }
    List<Event> Grants()
    {
        var steps = new Event(16161981, default);
        var mind = new Event(16161982, default);
        var passive = new Event(16161983, default);
        Add(steps, 3, 4, 0x0300, 2922, 1);
        for (int i = 0; i < 5; i++)
        {
            var e = i < 2 ? steps : passive;
            int group = i < 2 ? i + 1 : i - 1;
            if (i == 4) Add(e, 3, 4, 0x0300, 2100, 1);
            Add(e, 3, 4, group, ids[i], 1);
            Add(e, 1000, 1, 0x101 + (group << 16));
            Add(e, 2003, 91, skills[i]);
        }
        Add(mind, 3, 4, 0x0300, 2924, 1);
        Add(mind, 3, 4, 1, 673000, 1);
        Add(mind, 1000, 1, 0x010105);
        Add(mind, 3, 4, 2, 6100, 1);
        Add(mind, 1000, 1, 0x020103);
        Add(mind, 3, 4, 0x0303, 2462, 1);
        Add(mind, 1000, 1, 0x030101);
        Add(mind, 2003, 91, 660);
        List<Event> grants = [steps, mind, passive];
        var lots = Table("ItemLotParam");
        int[] memories = [5202, 5207, 5211];
        for (int i = 0; i < 3; i++)
        {
            int key = 12000 + 10 * i, id = 5800 + 10 * i;
            var lot = lots[id];
            Check(lot != null && Value(lot, "lotItemId01") == key && Value(lot, "lotItemCategory01") == 0x40000000 &&
                Value(lot, "lotItemNum01") == 1 && Value(lot, "getItemFlagId") == 50003470 + i && lots[id + 1] == null, "Inner boss unlock lot conflict " + id);
            for (int j = 1; j <= 8; j++) Check(Value(lot, $"lotItemBasePoint{j:D2}") == (j == 1 ? 1000 : 0), "Inner boss unlock weight conflict " + id);
            var unlock = new Event(16161984 + i, default);
            Add(unlock, 3, 4, 0x03ff, memories[i], 1);
            Add(unlock, 3, 4, 0x03ff, memories[i] + 100, 1);
            Add(unlock, 0, 0, 0xff0100);
            Add(unlock, 3, 4, 0x0301, key, 1);
            Add(unlock, 1000, 1, 0x010101);
            Add(unlock, 2003, 4, id);
            grants.Add(unlock);
        }
        return grants;
    }
    void Events(List<string> others)
    {
        var grants = Grants();
        foreach (var path in others)
        {
            current = path;
            var events = EMEVD.Read(path).Events;
            foreach (var grant in grants) Check(!events.Any(e => e.ID == grant.ID), "事件 ID 已被占用 / Event conflict " + grant.ID);
        }
        current = "event/common.emevd.dcx";
        string file = Path.Combine(tree, current);
        var c = EMEVD.Read(file);
        var boot = c.Events[0];
        Check(boot.ID == 0 && boot.Instructions[^1].Bank == 2000, "Unsupported constructor");
        bool dirty = false;
        foreach (var grant in grants)
        {
            int id = (int)grant.ID;
            var found = c.Events.Where(e => e.ID == id).ToArray();
            var calls = boot.Instructions.Where(x => x.Bank == 2000 && x.ID == 0 && x.ArgData.Length >= 8 && BitConverter.ToInt32(x.ArgData, 4) == id).ToArray();
            Check(found.Length <= 1 && (calls.Length == 0 || calls.Length == 1 && found.Length == 1 && calls[0].ArgData.SequenceEqual(Words(0, id, 0))), "Constructor conflict " + id);
            if (found.Length == 0)
            {
                c.Events.Add(grant);
                dirty = true;
            }
            else if (Signature(found[0]) != Signature(grant))
            {
                Check(id == 16161981 && Signature(found[0]) == "74B64B21AEC3ACB9C31DC6E50A8757A0EBD85D181E9C807EA8A3B9F89AA8C090", "Event ID conflict " + id);
                c.Events[c.Events.IndexOf(found[0])] = grant;
                dirty = true;
            }
            if (calls.Length == 0)
            {
                Add(boot, 2000, 0, 0, id, 0);
                dirty = true;
            }
        }
        if (!dirty) return;
        var bytes = c.Write(Format);
        Verify(c.Write(DCX.Type.None), EMEVD.Read(bytes).Write(DCX.Type.None), current);
        File.WriteAllBytes(file, bytes);
    }
}
