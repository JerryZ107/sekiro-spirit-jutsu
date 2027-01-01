"""Compare local vanilla and installed HKS. Requires lupa and rustc. No game process."""
import argparse
import csv
import re
import subprocess
import tempfile
from collections import Counter
from pathlib import Path

from lupa import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]


def rust_samples():
    """Compile the actual pure input functions, with a synthetic monotonic clock."""
    core = (ROOT / "src/core.rs").read_text(encoding="utf8")
    if "struct CameraStep" not in core:
        # Wall-only build: no direction is encoded, even with an active input.
        src = re.search(r"(?ms)^fn mark_virtual_action\b.*?^}", core)[0]
        src += "\nfn main() {println!(\"{}\",mark_virtual_action(0));}"
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "marker.rs"
            path.write_text(src, encoding="utf8")
            exe = path.with_suffix(".exe")
            subprocess.run(["rustc", "--edition=2024", str(path), "-o", str(exe)], check=True)
            marker = int(subprocess.check_output([str(exe)], text=True))
        assert marker == 1 << 23
        return dict.fromkeys(["key0"], marker)
    src = "use std::time::{Duration,Instant};\n"
    for pattern in ("fn mark_virtual_action", "fn step_sector", r"#\[derive\(Default\)\]\s*struct CameraStep", "impl CameraStep"):
        src += re.search(r"(?ms)^" + pattern + r"\b.*?^}", core)[0] + "\n"
    src += """
fn main() {
    let t = Instant::now();
    for i in -720..720 {
        let a = (i as f32 / 4.).to_radians();
        let d = step_sector(Some((a.sin(),a.cos())),[false;4]);
        println!("{} {}",i,mark_virtual_action(0,d));
    }
    for k in [1,3,2,6,4,12,8,9,0] {
        let d = step_sector(None,[1,2,4,8].map(|mask| k & mask != 0));
        println!("key{} {}",k,mark_virtual_action(0,d));
    }
    for r in [0.24_f32,0.25,0.26] {
        let d = step_sector(Some((r,0.)),[false;4]);
        println!("radius{} {}",r,mark_virtual_action(0,d));
    }
    for fps in [30,60,120,1000] {
        for frame in 0..=fps/5 {
            let ms = frame*1000000/fps;
            let mut state = CameraStep::default();
            state.update(true,true,3,t);
            let d = state.update(false,true,7,t+Duration::from_micros(ms));
            println!("{}:{} {}",fps,ms,mark_virtual_action(0,d));
        }
    }
}
"""
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "inputs.rs"
        path.write_text(src, encoding="utf8")
        exe = path.with_suffix(".exe")
        subprocess.run(["rustc", "--edition=2024", str(path), "-o", str(exe)], check=True)
        lines = subprocess.check_output([str(exe)], text=True).splitlines()
    return {key: int(value) for key, value in map(str.split, lines)}


class Player:
    def __init__(self, folder):
        def read(name):
            return (folder / f"c0000_{name}.hks").read_text(encoding="utf-8-sig")

        src = read("transition")
        lua = LuaRuntime()
        self.g = g = lua.globals()
        lua.execute("""
          function env(id, key)
            if id == 1118 then return 1 end
            if id == 1108 then return math.floor(bits / 2^key) % 2 end
            if id == 3036 then return assert(key) == effect and 1 or 0 end
            if id == 222 then return hit end
            if id == 3032 then return fb end
            if id == 236 then return strength end
            if id == 1121 then return 1 end
            if id == 1119 then return 0 end
            if id == 225 or id == 285 then return -1 end
            error(id)
          end
          function GetStyleType() return style end
          function _isNonCombatMode() return FALSE end
          function hkbGetVariable(k) return assert(_G[k], k) end
          function SetVariable(k,v) _G[k] = assert(v) end
          function act(id,v)
            if id == 3025 then tilt = v
            elseif id == 3019 then align = v
            elseif id == 159 then absorb = v
            elseif id == 141 then flag = v
            elseif id ~= 127 and id ~= 2019 then error(id) end
          end
          function FireEvent(name) assert(not event); event = name end
        """)
        for name in ("define", "cmsg"):
            lua.execute("\n".join(re.findall(
                r"(?m)^[A-Z][A-Z_0-9]*[ \t]*=[ \t]*-?[\d.]+[ \t]*(?=--|$)", read(name))))
        assert g.TRUE == 1 and g.FALSE == 0 and g.HKB_STATE_SPRINT_JUMP_START
        functions = ["_SetJumpDirection", "_setPositioningJumpTilt", "_execDamageStep",
                     "_set4DirJumpDir", "_set4DirJumpTilt", "_fireGroundStep",
                     "_set4DirStepDir", "_set4DirStepTilt", "_setProneDir", "_setDamageAbsorption"]
        if "function _BI_SidestepRequested(" in src:
            functions.append("_BI_SidestepRequested")
        for name in functions:
            lua.execute(re.search(rf"(?ms)^function {name}\(.*?^end\b", src)[0])
        self.run = {}
        for key, behavior in (("jump", "A_GROUND_JUMP"), ("step", "A_GROUND_STEP"), ("hit", "R_HIT_DAMAGE")):
            body = src.split(f"    elseif next_behavior == BEH_{behavior} then\n", 1)[1]
            body = body.split("\n    elseif next_behavior ==", 1)[0]
            self.run[key] = lua.eval("function()\n" + body + "\nend")
        self.names = {v: k.removeprefix("SELECTOR_GROUND_JUMP_TYPE_") for k, v in g.items()
                      if k.startswith("SELECTOR_GROUND_JUMP_TYPE_")}

    def case(self, action, bits, angle, move, level=1, speed=1, cancel=None,
             damage="SMALL", side="FRONT", fb="F", air=False, sprint=False):
        g = self.g
        g.bits, g.effect = bits, None
        if cancel:
            g.effect = g[f"SP_EF_REF_TAE_ENABLE_{cancel}_JUMP_CANCEL"]
            assert g.effect
        g.current_hkb_state = g.HKB_STATE_SPRINT_JUMP_START if sprint else -1
        g.MoveAngle, g.MoveSpeedLevel = move, speed
        g.JumpAngle, g.KickAngle = angle, angle
        g.JumpStickLevel, g.KickStickLevel = level, level
        g.style = g.STYLE_TYPE_FREE_FALL if air else g.STYLE_TYPE_STAND
        g.strength, g.hit, g.fb = g["DAMAGE_LEVEL_"+damage], g["DAMAGE_DIR_"+side], g["SELECTOR_DAMAGE_DIR_"+fb]
        assert all(x is not None for x in (g.style, g.strength, g.hit, g.fb))
        g.g_forceCrouch = 0
        fields = "event Selector_GroundJumpType tilt align DamageDirection absorb flag Selector_ProneDirection".split()
        for key in fields:
            g[key] = None
        self.run[action]()
        assert g.event, (action, damage)
        values = [g[k] for k in fields]
        if values[1] is not None:
            values[1] = self.names[values[1]]
        return tuple(values)


def compare(vanilla, installed, output):
    inputs = rust_samples()
    v, m = Player(vanilla), Player(installed)
    counts = {}
    errors = []
    centers = dict(FORWARD=0, BACKWARD=180, LEFTSIDE=-90, RIGHTSIDE=90)

    def bearing(result):
        if result[1] in centers:
            return (centers[result[1]] + (result[2] or 0) + 180) % 360 - 180
    neutral = inputs["key0"]
    native = len(inputs) == 1
    with output.open("w", newline="", encoding="utf-8-sig") as f:
        writer = csv.writer(f)
        writer.writerow(["group", "action", "Kick/JumpAngle", "MoveAngle", "sector", "params",
                         "vanilla", "installed_locked", "fixed", "vanilla_vs_installed", "locked_vs_fixed",
                         "step_nominal_delta_deg"])

        def check(group, action, angle, move, bits, **kw):
            base = v.case(action, 0, angle, move, **kw)
            locked = m.case(action, 0, angle, move, **kw)
            fixed = m.case(action, bits, angle, move, **kw)
            stats = counts.setdefault(group, Counter())
            stats.update(n=1, mod=base != locked, fixed=locked != fixed,
                         selector=locked[1] != fixed[1], event=locked[0] != fixed[0])
            delta = None
            if base[0] == fixed[0] == "W_GroundStep" and None not in (bearing(base), bearing(fixed)):
                delta = round((bearing(fixed) - bearing(base) + 180) % 360 - 180, 4)
                if group == "stick":
                    errors.append(abs(delta))
            writer.writerow([group, action, angle, move, bits >> 24, kw, base, locked, fixed,
                             base != locked, locked != fixed, delta])
            return base, fixed

        for i in range(-720, 720):
            a = i / 4
            check("stick", "step", a, a, inputs.get(str(i), neutral))
            check("expired", "step", a, a, neutral)
            check("jump", "jump", a, a, neutral)
            check("down", "jump", a, a, neutral, cancel="DOWN")
        for k, a in zip((1,3,2,6,4,12,8,9,0), (0,45,90,135,180,-135,-90,-45,0)):
            bits = inputs.get(f"key{k}", neutral)
            for action in ("step", "jump"):
                b = bits if action == "step" else neutral
                for cancel in (None, "HIT", "DOWN"):
                    check(f"keys-{action}-{cancel}", action, a, a, b, level=int(bool(k)),
                          speed=int(bool(k)), cancel=cancel)
                if k:
                    check("release-"+action, action, a, 0, b, speed=0)
                    check("late-"+action, action, 0, a, neutral, level=0)
                    for move in range(-180, 180, 45):
                        check("change-"+action, action, a, move, b)
                        check("recovery-"+action, action, a, move, b, cancel="DOWN")
                    if action == "step":
                        check("sprint-jump-step", action, a, -90, b, sprint=True)
        for k in (0.24, 0.25, 0.26):
            check("deadzone", "step", 0, 0, inputs.get(f"radius{k}", neutral), level=0, speed=0)
        for a in (-135, -90, -45, 0, 45, 90, 135, 180):
            check("down-idle", "step", 0, a, neutral, level=0, speed=0, cancel="DOWN")
        for key, bits in inputs.items():
            if ":" in key:
                check("time-"+key, "step", 90, -90, bits)
                check("live-"+key, "step", -90, -90, bits)
                check("down-"+key, "step", 90, -90, bits, cancel="DOWN")
        for air in (True, False):
            for side in ("FRONT", "BACK", "LEFT", "RIGHT"):
                for fb in ("F", "B"):
                    for damage in "SMALL MIDDLE LARGE PUSH EXLARGE SMALL_BLOW EX_BLAST UPPER FLING BREATH".split():
                        check("air-hit" if air else "ground-hit", "hit", 0, 0, neutral,
                              damage=damage, side=side, fb=fb, air=air)
    print("group total vanilla_vs_installed locked_vs_fixed selector_diff event_diff")
    for group, c in counts.items():
        if ":" not in group:
            print(group, c["n"], c["mod"], c["fixed"], c["selector"], c["event"])
    if native:
        assert not any(c["fixed"] for c in counts.values()), "native ground behavior changed"
    for fps in (() if native else (30,60,120,1000)):
        print(fps, "first different sample (us)", next(k for k,c in counts.items()
              if k.startswith(f"time-{fps}:") and c["fixed"]))
    print("total", sum(c["n"] for c in counts.values()))
    print("nominal abs step delta: max / mean / >=15 deg count",
          max(errors), sum(errors)/len(errors), sum(d >= 15 for d in errors))
    assert len(errors) == 1440
    assert not any(c["mod"] for c in counts.values()), "installed real lock differs from vanilla"
    assert not any(c["fixed"] for k,c in counts.items() if k.startswith(
        ("down", "recovery-", "ground-hit", "air-hit", "expired", "jump"))), "inspect new differences"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("vanilla", "installed", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    compare(args.vanilla, args.installed, args.output)
