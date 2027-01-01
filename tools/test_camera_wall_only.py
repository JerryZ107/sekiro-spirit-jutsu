"""Offline experiment: omit ground overrides in memory and keep the installed wall gate."""
import argparse
import re
from itertools import product
from pathlib import Path
from unittest.mock import patch

from compare_camera_motion import Player

MARK = 1 << 23


def player(folder, wall_only=False):
    file = folder / "c0000_transition.hks"
    src = file.read_text(encoding="utf-8-sig")
    if wall_only and "-- BI pseudo-lock" in src:
        for name in ("jump", "step v2"):
            src, n = re.subn(rf"(?ms)^( +)-- BI pseudo-lock {name}\n\1if .*?^\1end\n", "", src)
            assert n == 1, name
    read = Path.read_text
    with patch.object(Path, "read_text", lambda p, **kw: src if p == file else read(p, **kw)):
        p = Player(folder)
    g = p.g
    compile_lua = g.load
    compile_lua("""
        orig_env = env
        function env(id, key)
            if id == 1118 then return lock end
            return orig_env(id, key)
        end
        FireEventNoReset = FireEvent
        lock = 1
    """)()
    body = src.split("        elseif current_hkb_state == HKB_STATE_WALL_JUMP_READY or", 1)[1]
    body = body.split("\n        elseif current_hkb_state == HKB_STATE_SUB_ATTACK_JUMP_READY", 1)[0]
    dispatch = compile_lua("if current_hkb_state == HKB_STATE_WALL_JUMP_READY or" + body + "\nend")

    def wall(state, contact, turn, jump, speed, lock, bits):
        g.current_hkb_state = g[f"HKB_STATE_{state}_READY"]
        assert g.current_hkb_state
        g.lock, g.bits = lock, bits
        g.ContactWallAngle, g.Selector_WallContactType = contact, g["SELECTOR_WALL_CONTACT_TYPE_" +
                                                                   {0:"F", 90:"R", -90:"L", 180:"B"}[contact]]
        g.TurnAngle, g.JumpAngle = turn, jump
        g.MoveSpeedLevel, g.JumpStickLevel = speed, speed
        keys = "event Selector_WallJumpType Selector_GroundJumpType tilt align EnablePositioningJumpLand".split()
        for k in keys:
            g[k] = None
        dispatch()
        assert g.event
        return tuple(g[k] for k in keys)

    return p, wall


def test(vanilla, installed):
    v, vw = player(vanilla)
    candidate, cw = player(installed, True)
    angles = range(-180, 180, 45)
    count = 0
    for action, a, move, strength, speed in product(("step","jump"), range(-180,180), angles, (0,1), (0,1)):
        expected = v.case(action, 0, a, move, strength, speed)
        actual = candidate.case(action, MARK, a, move, strength, speed)
        assert expected == actual, (action, a, move, strength, speed, expected, actual)
        count += 1
    print("ground matched locked", count)
    for state in ("WALL_JUMP","HANG_JUMP","HANG_FOOT_HOLD_JUMP","COVER_TO_WALL_JUMP","BOUNCE_WALL_JUMP"):
        total = diff = 0
        for args in product((0,90,-90,180), angles, angles, (0,1)):
            unlocked = vw(state, *args, 0, 0)
            locked = vw(state, *args, 1, 0)
            assert cw(state, *args, 1, MARK) == unlocked
            assert cw(state, *args, 1, 0) == locked
            diff += locked != unlocked
            total += 1
        print(state, "matched free and real controls", total, "different without marker", diff)
    for bits in (0,MARK):
        print("wall example", bits, cw("WALL_JUMP", 0, 90, 0, 1, 1, bits))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("vanilla", type=Path)
    parser.add_argument("installed", type=Path)
    args = parser.parse_args()
    test(args.vanilla, args.installed)
