from pathlib import Path

import numpy as np
from PIL import Image

import jumps


def film(folder: Path, levels: list[int]) -> Path:
    """A dark picture whose 10x10 patch at (130, 10) has these levels, one after the other."""
    folder.mkdir()
    for i, level in enumerate(levels):
        picture = np.full((240, 240), 20, np.uint8)
        picture[10:20, 130:140] = level
        Image.fromarray(picture).save(folder / f"{i:02}.png")
    return folder


def test_blinking_patch_is_found_and_a_steady_change_is_not(tmp_path):
    calm = jumps.read(film(tmp_path / "calm", [20] * 8))
    fading = jumps.read(film(tmp_path / "fading", [20, 45, 70, 95, 120, 145, 170, 195]))
    blinking = jumps.read(film(tmp_path / "blinking", [20, 60] * 4))
    assert jumps.worse(calm, fading) == []
    assert jumps.worse(calm, blinking) == [{"box": [120, 0, 240, 120], "base": 0.0, "cand": 100.0}]
    assert jumps.worse(blinking, blinking) == []
