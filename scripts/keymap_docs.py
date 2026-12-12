#!/usr/bin/env python3
"""
keymap_docs.py - draw the Parix 42 keymap from config/keyboard.toml.

    python3 scripts/keymap_docs.py [--toml config/keyboard.toml]
                                   [--vial config/vial.json]
                                   [--out docs/keymap.svg]

The physical key positions come from config/layout.json (the keys where they
are on the PCB; config/vial.json's grid if that file is missing), the layers
and combos from keyboard.toml, so the drawing can never disagree with the
firmware. Rendering is done by keymap-drawer
(`pip install keymap-drawer==0.23.0`), which must be on PATH as `keymap`.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:
    sys.exit("Python 3.11+ is required (tomllib)")

KEYS = 42

# Keycode -> label on the key
KEYCODE_DISPLAY: dict[str, str] = {
    **{f"Kc{i}": str(i) for i in range(10)},
    **{f"F{i}": f"F{i}" for i in range(1, 13)},
    "Comma": ",", "Dot": ".", "Slash": "/", "Quote": "'", "Grave": "`",
    "Semicolon": ";", "Equal": "=", "Minus": "-", "Backslash": "\\",
    "LeftBracket": "[", "RightBracket": "]",
    "Left": "←", "Down": "↓", "Up": "↑", "Right": "→",
    "Home": "Home", "End": "End", "PageUp": "PgUp", "PageDown": "PgDn",
    "Insert": "Ins", "CapsLock": "Caps", "CapsWordToggle": "Caps Word",
    "Enter": "Enter", "Backspace": "Bspc", "Delete": "Del", "Escape": "Esc",
    "Tab": "Tab", "Menu": "Menu", "PrintScreen": "PrtSc",
    "ScrollLock": "ScrLk", "Pause": "Pause", "Space": "Space",
    "AudioVolUp": "Vol+", "AudioVolDown": "Vol-", "AudioMute": "Mute",
    "MediaPlayPause": "Play", "MediaStop": "Stop",
    "MediaPrevTrack": "Prev", "MediaNextTrack": "Next",
    "BrightnessUp": "Bri+", "BrightnessDown": "Bri-",
    "MouseLeft": "Ptr ←", "MouseDown": "Ptr ↓", "MouseUp": "Ptr ↑", "MouseRight": "Ptr →",
    "MouseWheelLeft": "Whl ←", "MouseWheelDown": "Whl ↓",
    "MouseWheelUp": "Whl ↑", "MouseWheelRight": "Whl →",
    "MouseBtn1": "L click", "MouseBtn2": "R click", "MouseBtn3": "M click",
    # ble_profiles_num = 4 gives these User keys their meaning
    "User0": "BT 1", "User1": "BT 2", "User2": "BT 3", "User3": "BT 4",
    "User4": "BT next", "User5": "BT prev", "User6": "BT clear", "User7": "USB/BT",
    "User10": "OLED -", "User11": "OLED +",
    # the pointer's speed keys and sniper (vendor/rmk: pointing.rs)
    "User12": "Ptr slow", "User13": "Ptr fast", "User14": "Sniper", "User15": "Ptr cal",
    "LGui": "Cmd", "RGui": "Cmd", "LAlt": "Opt", "RAlt": "Opt",
    "LCtrl": "Ctrl", "RCtrl": "Ctrl", "LShift": "Shift", "RShift": "Shift",
    "No": "", "_______": "",
}
MOD_SYM = {"LGui": "⌘", "RGui": "⌘", "LAlt": "⌥", "RAlt": "⌥",
           "LCtrl": "⌃", "RCtrl": "⌃", "LShift": "⇧", "RShift": "⇧"}
SHIFTED_DISPLAY = {
    "Kc1": "!", "Kc2": "@", "Kc3": "#", "Kc4": "$", "Kc5": "%", "Kc6": "^",
    "Kc7": "&", "Kc8": "*", "Kc9": "(", "Kc0": ")", "Minus": "_", "Equal": "+",
    "LeftBracket": "{", "RightBracket": "}", "Backslash": "|", "Semicolon": ":",
    "Grave": "~", "Quote": '"', "Slash": "?", "Dot": ">", "Comma": "<",
}


def tokenize(keys: str) -> list[str]:
    """Split on whitespace outside parentheses: 'MT(A, LGui, HRM) G' -> 2 tokens."""
    out, buf, depth = [], [], 0
    for ch in keys:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        if ch.isspace() and depth == 0:
            if buf:
                out.append("".join(buf))
                buf = []
        else:
            buf.append(ch)
    if buf:
        out.append("".join(buf))
    return out


def labels(token: str, layer_names: list[str]) -> tuple[str, str | None]:
    """(tap label, hold label or None) for one keyboard.toml key token."""
    m = re.fullmatch(r"MT\(\s*(\w+)\s*,\s*(\w+)(?:\s*,\s*\w+)?\s*\)", token)
    if m:
        return KEYCODE_DISPLAY.get(m[1], m[1]), KEYCODE_DISPLAY.get(m[2], m[2])
    m = re.fullmatch(r"LT\(\s*(\d+)\s*,\s*(\w+)(?:\s*,\s*\w+)?\s*\)", token)
    if m:
        n = int(m[1])
        return KEYCODE_DISPLAY.get(m[2], m[2]), layer_names[n] if n < len(layer_names) else f"L{n}"
    m = re.fullmatch(r"TG\(\s*(\d+)\s*\)", token)
    if m:
        n = int(m[1])
        name = layer_names[n] if n < len(layer_names) else str(n)
        # (the DISPOFF layer does nothing but blank the screen)
        return ("Screen on/off" if name == "DISPOFF" else f"{name} on/off"), None
    m = re.fullmatch(r"WM\(\s*(\w+)\s*,\s*(.+?)\s*\)", token)
    if m:
        mods = [s.strip() for s in m[2].split("|")]
        sym = "".join(MOD_SYM.get(x, x) for x in mods)
        if m[1] == "No":
            return ("Hyper" if len(mods) == 4 else sym), None
        return sym + KEYCODE_DISPLAY.get(m[1], m[1]), None
    m = re.fullmatch(r"SHIFTED\(\s*(\w+)\s*\)", token)
    if m:
        return SHIFTED_DISPLAY.get(m[1], KEYCODE_DISPLAY.get(m[1], m[1])), None
    return KEYCODE_DISPLAY.get(token, token), None


def load(toml_path: Path) -> tuple[list[dict], list[dict], list[str]]:
    data = tomllib.loads(toml_path.read_text())
    # RMK 0.9 moved the layers under [keymap] and renamed matrix_map to map;
    # the older shape is still read so the script works on either.
    raw_layers = data.get("keymap", {}).get("layer") or data["layer"]
    names = [l["name"] for l in raw_layers]
    layers = []
    for layer in raw_layers:
        tokens = tokenize(layer["keys"])
        if len(tokens) != KEYS:
            sys.exit(f"layer {layer['name']}: {len(tokens)} keys, expected {KEYS}")
        layers.append({"name": layer["name"], "tokens": tokens,
                       "keys": [labels(t, names) for t in tokens]})
    matrix = [tuple(int(n) for n in re.findall(r"\d+", t))
              for t in tokenize(data["layout"].get("map") or data["layout"]["matrix_map"])]
    combos = data.get("behavior", {}).get("combo", {}).get("combos", [])
    return layers, combos, [f"{r},{c}" for r, c in matrix]


def physical_layout(vial_path: Path, order: list[str]) -> dict:
    """QMK info.json-style layout from the Vial KLE, in keyboard.toml key order."""
    kle = json.loads(vial_path.read_text())["layouts"]["keymap"]
    pos: dict[str, dict] = {}
    # KLE semantics: a cursor walks each row. A dict before a key moves the
    # cursor by its x / y; rx / ry set the rotation origin and put the cursor
    # there; r is kept until changed. After a key the cursor moves on by the
    # key's width; after a row it goes back to rx and down by one.
    r, rx, ry = 0.0, 0.0, 0.0
    cy = 0.0
    for row in kle:
        cx = rx
        w, h = 1.0, 1.0
        for item in row:
            if isinstance(item, dict):
                if "r" in item:
                    r = item["r"]
                if "rx" in item or "ry" in item:
                    rx, ry = item.get("rx", rx), item.get("ry", ry)
                    cx, cy = rx, ry
                cx += item.get("x", 0.0)
                cy += item.get("y", 0.0)
                w, h = item.get("w", 1.0), item.get("h", 1.0)
                continue
            key = {"x": cx, "y": cy, "w": w, "h": h}
            if r:
                key.update({"r": r, "rx": rx, "ry": ry})
            pos[item] = key
            cx += w
            w, h = 1.0, 1.0
        cy += 1.0
    missing = [m for m in order if m not in pos]
    if missing:
        sys.exit(f"vial.json has no key for matrix position(s) {missing}")
    return {"keyboard_name": "Parix 42",
            "layouts": {"LAYOUT": {"layout": [pos[m] for m in order]}}}


def yaml_str(s: str) -> str:
    return json.dumps(s, ensure_ascii=False)


# How the drawing looks (keymap-drawer's draw_config). Two layers side by
# side; the combos in small diagrams of their own under the layers, not on
# top of the BASE layer's keys, where they hid the hold labels. Light only:
# `dark_mode: auto` follows the reader's system, not the page it is shown on,
# and came out as dark keys on GitHub's white page.
DRAW_CONFIG = """
draw_config:
  n_columns: 2
  separate_combo_diagrams: true
  combo_diagrams_scale: 3
  append_colon_to_layer_header: false
  dark_mode: false
  key_w: 62
  key_h: 56
  split_gap: 36
  outer_pad_w: 24
  outer_pad_h: 44
  shrink_wide_legends: 6
  footer_text: "Small text: when held. Orange: the key held to reach the layer. Dashed: unused."
  svg_extra_style: |
    svg.keymap { font-family: ui-sans-serif, -apple-system, "Segoe UI", Helvetica, Arial, sans-serif; }
    text.label { font-size: 17px; font-weight: 600; letter-spacing: 0.04em; }
    text.hold { font-size: 10.5px; font-weight: 600; fill: #57606a; }
    rect.off { fill: none; stroke: #c9d1d9; stroke-dasharray: 3 3; }
    rect.held { fill: #fff1e5; stroke: #d4691e; stroke-width: 1.6; }
    text.held { fill: #9a4a12; font-weight: 700; }
    text.trans { fill: #8c959f; }
    text.footer { font-size: 10px; fill: #57606a; }
"""


def key_spec(token: str, tap: str, hold: str | None) -> str:
    """One key as keymap-drawer YAML: a transparent key is a triangle, an
    unused one a dashed outline, the rest their labels."""
    if token == "_______":
        return '{t: "\u25bd", type: trans}'
    if token == "No":
        return '{t: "", type: "off"}'
    if hold is None:
        return yaml_str(tap)
    return f"{{t: {yaml_str(tap)}, h: {yaml_str(hold)}}}"


def build_yaml(layers: list[dict], combos: list[dict], info_json: str) -> str:
    lines = ["layout:", f"  qmk_info_json: {yaml_str(info_json)}",
             "  layout_name: LAYOUT", "", "layers:"]
    base = layers[0]["tokens"]
    # which BASE key is held to reach each layer: LT(n, key) at that position
    holder: dict[int, list[int]] = {}
    for i, tok in enumerate(base):
        m = re.fullmatch(r"LT\(\s*(\d+)\s*,.*\)", tok)
        if m:
            holder.setdefault(int(m[1]), []).append(i)
    skipped = []
    for n, layer in enumerate(layers):
        if n and all(t == "_______" for t in layer["tokens"]):
            skipped.append(layer["name"])       # nothing to show (DISPOFF)
            continue
        lines.append(f"  {layer['name']}:")
        for i, (tok, (tap, hold)) in enumerate(zip(layer["tokens"], layer["keys"])):
            if n and i in holder.get(n, ()) and tok in ("_______", "No"):
                lines.append(f"    - {{t: {yaml_str(layers[0]['keys'][i][0])}, type: held}}")
            else:
                lines.append(f"    - {key_spec(tok, tap, hold)}")
        lines.append("")
    names = [l["name"] for l in layers]
    drawn = []
    for combo in combos:
        try:
            idx = [base.index(a) for a in combo["actions"]]
        except ValueError:
            continue  # a combo on a key that is not on BASE: not drawn
        out, _ = labels(combo["output"], names)
        drawn.append(f"  - {{p: {idx}, k: {yaml_str(out)}, l: [{names[0]}]}}")
    if drawn:
        lines += ["combos:"] + drawn + [""]
    return "\n".join(lines)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--toml", default="config/keyboard.toml")
    ap.add_argument("--vial", default="config/vial.json")
    ap.add_argument("--layout", default="config/layout.json",
                    help="the keys' real positions; without it, the Vial layout's")
    ap.add_argument("--out", default="docs/keymap.svg")
    a = ap.parse_args()

    layers, combos, order = load(Path(a.toml))
    # The keys where they really are -- column stagger, the thumb keys' fan
    # and the long innermost one -- from the PCB (config/layout.json); the
    # Vial layout is a tidied grid and did not look like the keyboard.
    if Path(a.layout).exists():
        info = json.loads(Path(a.layout).read_text())
        info.pop("_comment", None)
        if len(info["layouts"]["LAYOUT"]["layout"]) != KEYS:
            sys.exit(f"{a.layout}: not {KEYS} keys")
    else:
        info = physical_layout(Path(a.vial), order)
    with tempfile.TemporaryDirectory() as tmp:
        info_path = os.path.join(tmp, "info.json")
        Path(info_path).write_text(json.dumps(info))
        yaml_path = os.path.join(tmp, "keymap.yaml")
        Path(yaml_path).write_text(build_yaml(layers, combos, info_path))
        Path(a.out).parent.mkdir(parents=True, exist_ok=True)
        cfg_path = os.path.join(tmp, "config.yaml")
        Path(cfg_path).write_text(DRAW_CONFIG)
        r = subprocess.run(["keymap", "-c", cfg_path, "draw", "-o", a.out, yaml_path],
                           capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"keymap draw failed:\n{r.stderr}")
    size = Path(a.out).stat().st_size
    print(f"{a.out}: {len(layers)} layers, {len(combos)} combos, {size:,} bytes")


if __name__ == "__main__":
    main()
