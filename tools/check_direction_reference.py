"""Read-only comparison of observed action bearings against a world point (degrees)."""
import argparse
import math
import re
import statistics
from pathlib import Path


def wrap(angle):
    return (angle + 180) % 360 - 180


def check(log, target_x, target_z):
    text = log.read_text(encoding="utf-8-sig", errors="replace").split("DIRECTION trace ready")[-1]
    inputs = {}
    for frame, keys, cam, x, z in re.findall(
        r"DIRECTION input frame=(\d+).*?virtual=true .*?WDSA=\[(.*?)\] stick=None cam=(\S+) .*?xyz=\((.*?),[^,]+,(.*?)\)", text
    ):
        w, d, s, a = (int(v == "true") for v in keys.split(", "))
        if (d - a, w - s) != (0, 0):
            inputs[int(frame)] = (math.degrees(math.atan2(d - a, w - s)), float(cam), float(x), float(z))
    observed, errors, replay = [], [], []
    events = re.findall(r"DIRECTION hks frame=(\d+) action=(\w+) virtual=true KickAngle=(\S+) .*?JumpAngle=(\S+)", text)
    print("frame action inferred predicted residual")
    for frame, action, kick, jump in events:
        if int(frame) not in inputs:
            continue
        key, cam, x, z = inputs[int(frame)]
        reference = wrap(cam + key - float(kick if action == "step" else jump))
        predicted = math.degrees(math.atan2(target_x - x, target_z - z))
        error = wrap(reference - predicted)
        print(frame, action, f"{reference:.4f} {predicted:.4f} {error:+.4f}")
        observed.append(reference)
        errors.append(error)
        # Rebase the recorded action from the hypothesized origin to the
        # five-unit target. This checks geometry only, not the running hook.
        vx, vz = x + 5 * math.sin(math.radians(cam)), z + 5 * math.cos(math.radians(cam))
        virtual = math.degrees(math.atan2(vx-x, vz-z))
        replay.append(wrap(float(kick if action == "step" else jump) + predicted - virtual - key))
    if not errors:
        raise ValueError("No matching virtual keyboard input and HKS frames")
    center = math.degrees(math.atan2(sum(math.sin(math.radians(a)) for a in observed),
                                     sum(math.cos(math.radians(a)) for a in observed)))
    print(f"matched={len(errors)}/{len(events)} constant={center:.5f}")
    print(f"geometric replay vs keys max_abs={max(map(abs,replay)):.5f}")
    for label, values in (("constant", [wrap(a - center) for a in observed]), ("point", errors)):
        print(f"{label} mean_abs={statistics.mean(map(abs, values)):.5f} max_abs={max(map(abs, values)):.5f}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--point", nargs=2, type=float, default=(0, 0), metavar=("X", "Z"))
    args = parser.parse_args()
    check(args.log, *args.point)
