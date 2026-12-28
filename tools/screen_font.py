"""Writes the stroke font and the words of the cockpit screens into web/src/shaders/screens.wgsl.

    python tools/screen_font.py

A character is up to 15 points on a grid: x 0..7, y 0..13 with the baseline at 3, x-height at 10 and
capitals at 13. Lines are separated by "/". It becomes 16 bytes: the width, then one byte per point
(bit 7 lifts the pen, bits 4..6 are x, bits 0..3 are y), 0xff after the last one.
A word becomes 16 character codes, 0 after the last one.
"""
from pathlib import Path

SHADER = Path(__file__).resolve().parent.parent / "web/src/shaders/screens.wgsl"
BEGIN, END = "// <font: tools/screen_font.py>\n", "// </font>\n"

ROUND = "1,3 0,4 0,12 1,13 5,13 6,12 6,4 5,3 1,3"
# Digits first: code of a digit = its value + 1.
FONT = [
    ("0", 6, ROUND),
    ("1", 6, "1,11 4,13 4,3"),
    ("2", 6, "0,12 1,13 5,13 6,12 6,9 5,8 1,8 0,7 0,3 6,3"),
    ("3", 6, "0,13 5,13 6,12 6,9 5,8 2,8 / 5,8 6,7 6,4 5,3 0,3"),
    ("4", 6, "1,13 0,7 6,7 / 5,10 5,3"),
    ("5", 6, "6,13 0,13 0,8 5,8 6,7 6,4 5,3 0,3"),
    ("6", 6, "6,13 1,13 0,12 0,4 1,3 5,3 6,4 6,7 5,8 0,8"),
    ("7", 6, "0,13 6,13 3,3"),
    ("8", 6, "5,8 1,8 0,9 0,12 1,13 5,13 6,12 6,9 5,8 6,7 6,4 5,3 1,3 0,4 1,8"),
    ("9", 6, "0,3 5,3 6,4 6,12 5,13 1,13 0,12 0,9 1,8 6,8"),
    (" ", 2, ""),
    ("A", 6, "0,3 2,13 4,13 6,3 / 1,6 5,6"),
    ("B", 6, "5,8 6,9 6,12 5,13 0,13 0,3 5,3 6,4 6,7 5,8 0,8"),
    ("C", 6, "6,11 5,13 1,13 0,12 0,4 1,3 5,3 6,5"),
    ("D", 6, "0,3 0,13 4,13 6,11 6,5 4,3 0,3"),
    ("E", 6, "6,13 0,13 0,3 6,3 / 0,8 5,8"),
    ("F", 6, "6,13 0,13 0,3 / 0,8 5,8"),
    ("G", 6, "6,11 5,13 1,13 0,12 0,4 1,3 5,3 6,4 6,8 3,8"),
    ("H", 6, "0,3 0,13 / 6,3 6,13 / 0,8 6,8"),
    ("I", 0, "0,3 0,13"),
    ("L", 5, "0,13 0,3 5,3"),
    ("M", 7, "0,3 0,13 3,6 4,6 7,13 7,3"),
    ("N", 6, "0,3 0,13 6,3 6,13"),
    ("O", 6, ROUND),
    ("P", 6, "0,3 0,13 5,13 6,12 6,8 5,7 0,7"),
    ("R", 6, "0,3 0,13 5,13 6,12 6,8 5,7 0,7 / 3,7 6,3"),
    ("S", 6, "6,12 5,13 1,13 0,12 0,9 1,8 5,8 6,7 6,4 5,3 1,3 0,4"),
    ("T", 6, "0,13 6,13 / 3,13 3,3"),
    ("X", 6, "0,3 6,13 / 0,13 6,3"),
    ("Y", 6, "0,13 3,8 6,13 / 3,8 3,3"),
    ("a", 5, "1,10 4,10 5,9 5,3 1,3 0,4 0,6 1,7 5,7"),
    ("c", 5, "5,9 4,10 1,10 0,9 0,4 1,3 4,3 5,4"),
    ("d", 5, "5,13 5,3 1,3 0,4 0,9 1,10 5,10"),
    ("e", 5, "0,7 5,7 5,9 4,10 1,10 0,9 0,4 1,3 5,3"),
    ("f", 3, "3,13 2,13 1,12 1,3 / 0,10 3,10"),
    ("g", 5, "5,10 5,1 4,0 1,0 / 5,10 1,10 0,9 0,4 1,3 5,3"),
    ("h", 5, "0,13 0,3 / 0,10 4,10 5,9 5,3"),
    ("i", 0, "0,3 0,10 / 0,12 0,13"),
    ("k", 5, "0,13 0,3 / 5,10 0,6 / 2,7 5,3"),
    ("l", 0, "0,13 0,3"),
    ("m", 7, "0,3 0,10 3,10 3,3 / 3,10 6,10 7,9 7,3"),
    ("n", 5, "0,3 0,10 4,10 5,9 5,3"),
    ("o", 5, "1,3 0,4 0,9 1,10 4,10 5,9 5,4 4,3 1,3"),
    ("p", 5, "0,0 0,10 4,10 5,9 5,4 4,3 0,3"),
    ("r", 3, "0,3 0,10 / 0,8 2,10 3,10"),
    ("s", 5, "5,10 1,10 0,9 0,8 1,7 4,7 5,6 5,4 4,3 0,3"),
    ("t", 3, "1,12 1,4 2,3 3,3 / 0,10 3,10"),
    ("u", 5, "0,10 0,4 1,3 5,3 / 5,10 5,3"),
    ("v", 5, "0,10 2,3 3,3 5,10"),
    ("w", 7, "0,10 1,3 3,10 4,10 6,3 7,10"),
    ("x", 5, "0,3 5,10 / 0,10 5,3"),
    ("y", 5, "0,10 3,3 / 5,10 2,0 1,0"),
    ("z", 5, "0,10 5,10 0,3 5,3"),
    ("-", 3, "0,8 3,8"),
    ("/", 4, "0,3 4,13"),
    (".", 0, "0,3 0,4"),
    (":", 0, "0,5 0,6 / 0,9 0,10"),
    ("°", 2, "0,11 0,13 2,13 2,11 0,11"),
]

WORDS = [
    "STRADA", "SPORT", "CORSA", "R", "N", "ESC", "ANT", "POST", "CARICO", "ALA", "SISTEMA ALA", "Cx", "RPM", "x1000", "km", "km/h", "0.0",
    "FM", "102.4 MHz", "°C", "Bar", "170", "130", "50", "10", "4", "0",
    "Navigation", "TMC", "Memory", "Route", "Nav-Info", "Map", "Country", "Town/Postcode", "Street", "Italy", "Special dest.", "Start guidance",
    "20.5°C", "16:38", "1234567", "001011", "380", "Engine too hot",
]


def packed(data: list[int]) -> str:
    assert len(data) <= 16, data
    data = data + [0] * (16 - len(data))
    return "vec4u(" + ", ".join(f"0x{int.from_bytes(bytes(data[i:i + 4]), 'little'):x}u" for i in range(0, 16, 4)) + ")"


def character(width: int, lines: str) -> list[int]:
    points = []
    for line in lines.split("/"):
        for i, p in enumerate(line.split()):
            x, y = map(int, p.split(","))
            assert x < 8 and y < 14
            points.append((0x80 if i == 0 else 0) | x << 4 | y)
    return [width] + points + ([0xFF] if len(points) < 15 else [])


def name(word: str) -> str:
    return "T_" + "".join(c.upper() if c.isascii() and c.isalnum() else "_" for c in word)


def block() -> str:
    code = {c: i + 1 for i, (c, _, _) in enumerate(FONT)}
    out = [f"const FONT = array<vec4u, {len(FONT) + 1}>(", "  vec4u(0u),"]
    out += [f"  {packed(character(w, s))}, // {c}" for c, w, s in FONT]
    out += [");"]
    out += [f"const {name(w)} = {packed([code[c] for c in w])}; // {w}" for w in WORDS]
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    text = SHADER.read_text(encoding="utf8")
    head, rest = text.split(BEGIN)
    SHADER.write_text(head + BEGIN + block() + END + rest.split(END)[1], encoding="utf8", newline="\n")
