"""Run the installed HKS step selectors against simulated input (requires lupa)."""
import re
import sys
from pathlib import Path

from lupa import LuaRuntime


def check(folder: Path):
    source = (folder / "c0000_transition.hks").read_text(encoding="utf-8-sig")
    defines = (folder / "c0000_define.hks").read_text(encoding="utf-8-sig")
    lua = LuaRuntime()
    g = lua.globals()
    lua.execute("""
        TRUE, FALSE = 1, 0
        function env(id, bit)
            if id == 1118 then return locked end
            return math.floor(bits / (2 ^ bit)) % 2
        end
        function hkbGetVariable(k) return _G[k] end
        function SetVariable(k,v) _G[k] = v end
        function act(id, v) if id == 3025 then tilt = v end end
        function FireEvent(name) event = name end
        MoveSpeedLevel, MoveAngle, KickStickLevel, KickAngle = 0, 180, 1, -90
    """)
    for line in defines.splitlines():
        if line.startswith(("PRM_4DIR_STEP_", "SELECTOR_GROUND_JUMP_TYPE_")):
            lua.execute(line)
    for name in ("_fireGroundStep", "_set4DirStepDir", "_set4DirStepTilt"):
        lua.execute(re.search(rf"(?ms)^function {name}\(.*?^end\b", source)[0])
    wall = source.split("elseif current_hkb_state == HKB_STATE_WALL_JUMP_READY or", 1)[1]
    condition = wall.splitlines()[1].strip().removeprefix("if ").removesuffix(" then")
    locked_wall = lua.eval("function() return " + condition + " end")
    g.locked = 1
    native = "-- BI direction sample step" in source
    for sector in range(9):
        g.bits = (1 << 23) | (sector << 24)
        g.tilt, g.event = 0, None
        g._fireGroundStep(-1)
        assert g.event == "W_GroundStep" and not locked_wall()
        if native:
            assert g.Selector_GroundJumpType == 3 and g.tilt == 0
        elif sector:
            angle = {1: 0, 2: 180, 3: -90, 4: 90}[g.Selector_GroundJumpType] + g.tilt
            assert abs((angle - (sector - 1) * 45 + 180) % 360 - 180) < 0.02
        else:
            assert g.Selector_GroundJumpType == 0
    for g.bits in (0, (1 << 22) | (1 << 23)):
        g._fireGroundStep(-1)
        assert g.Selector_GroundJumpType == 3 and locked_wall()
    g.locked = 0
    g._fireGroundStep(-1)
    assert g.Selector_GroundJumpType == 0 and not locked_wall()
    print("OK: 8 step bearings, neutral, real lock, Ashina marker, unlocked, wall dispatch")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
