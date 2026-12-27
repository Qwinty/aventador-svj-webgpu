"""Acoustic gate for the synthesized L539 (docs/GAUNTLET.md §9). Coordinator-owned.

  python tools/check_audio.py --input artifacts/audio --out artifacts/audio_report
  python tools/check_audio.py --refs-only --out artifacts/audio_refs    # describe the real recordings

Input: 48 kHz WAVs with a JSON sidecar per file (`idle_850rpm.json`):
  {"rpm": [[seconds, rpm], ...], "events": [{"t": seconds, "type": "upshift|downshift|lift|start"}]}
Needs the five standard files plus `aux_dyno_pull_strada.wav` (same pull in STRADA, for the valve check).
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.io import wavfile
from scipy.signal import find_peaks, stft

ROOT = Path(__file__).resolve().parent.parent
RATE = 48_000
FILES = ["idle_850rpm", "cold_start_bark", "free_rev_blips", "dyno_pull_3rd_to_8500", "corsa_isr_shifts"]
STRADA = "aux_dyno_pull_strada"
# Neutral, foot still: how most visitors hear the car.
STEADY = {"steady_2000": 2000, "steady_3000": 3000, "steady_4200": 4200, "steady_6000": 6000}
LIMITER = "neutral_limiter"
TILT_BAND = (250.0, 8000.0)


def read(path: Path) -> tuple[int, np.ndarray]:
    rate, x = wavfile.read(path)
    if np.issubdtype(x.dtype, np.integer):
        x = x / np.iinfo(x.dtype).max
    x = np.asarray(x, dtype=np.float64)
    return rate, x if x.ndim == 2 else x[:, None]


def spectrum(x: np.ndarray, rate: int, n: int = 8192):
    f, t, z = stft(x, rate, nperseg=n, noverlap=n - n // 4, padded=False, boundary=None)
    return f, t, np.abs(z) ** 2


def tilt(x: np.ndarray, rate: int) -> float:
    """dB per octave of third-octave band levels: positive is brighter."""
    f, _, p = spectrum(x, rate)
    mean = p.mean(axis=1)
    centres = np.geomspace(*TILT_BAND, 16)
    bands = [10 * np.log10(mean[(f >= c / 2 ** (1 / 6)) & (f < c * 2 ** (1 / 6))].mean() + 1e-20) for c in centres]
    return float(np.polyfit(np.log2(centres), bands, 1)[0])


def order_prominence(x, rate, rpm_track, order: float) -> float:
    """Median over time of (level at the order) - (local floor), dB."""
    f, t, p = spectrum(x, rate)
    rpm = np.interp(t, *np.array(rpm_track).T)
    out = []
    for k, r in enumerate(rpm):
        centre = order * r / 60
        if r < 600 or centre < 30 or centre > rate * 0.45:
            continue
        near = np.abs(f - centre) <= max(2 * f[1], centre * 0.03)
        around = (np.abs(f - centre) <= centre * 0.5 / max(order / 3, 1) + 40) & ~near
        out.append(10 * np.log10(p[near, k].max() + 1e-20) - 10 * np.log10(np.median(p[around, k]) + 1e-20))
    return float(np.median(out)) if out else float("-inf")


def drone(x, rate, rpm: float) -> float:
    """Order 1.5 against the strongest firing order at steady revs, dB. Real cars: -6 to -27. On top it is a propeller."""
    f, _, p = spectrum(x, rate)
    mean = p.mean(axis=1)
    level = lambda order: mean[np.abs(f - order * rpm / 60) <= 2 * f[1]].max()
    return float(10 * np.log10(level(1.5) / max(level(o) for o in (3, 6, 9, 12))))


def loop_correlation(x: np.ndarray, rate: int) -> float:
    """Highest normalised autocorrelation for lags of 0.25-3 s: a loop approaches 1."""
    step = rate // 12_000
    y = x[: len(x) // step * step].reshape(-1, step).mean(axis=1)
    y = y - y.mean()
    n = len(y) // 2
    lags = range(3_000, min(36_000, n))
    size = 1 << int(np.ceil(np.log2(2 * len(y))))
    head = y[:n]
    cross = np.fft.irfft(np.fft.rfft(y, size) * np.conj(np.fft.rfft(head, size)), size)
    energy = np.concatenate([[0], np.cumsum(y**2)])
    return max((cross[l] / np.sqrt((head @ head) * (energy[l + n] - energy[l]) + 1e-20) for l in lags), default=0.0)


def envelope(x: np.ndarray, rate: int, ms: float = 5) -> tuple[np.ndarray, float]:
    n = int(rate * ms / 1000)
    return np.sqrt((x[: len(x) // n * n].reshape(-1, n) ** 2).mean(axis=1)), n / rate


def picture(x: np.ndarray, rate: int, path: Path, title: str, rpm_track=None):
    f, t, p = spectrum(x, rate, 4096)
    db = 10 * np.log10(p + 1e-14)
    lo, hi = db.max() - 80, db.max()
    h, top = 480, np.log2(12_000 / 40)
    rows = np.searchsorted(f, 40 * 2 ** (np.linspace(1, 0, h) * top)).clip(0, len(f) - 1)
    img = ((db[rows] - lo) / (hi - lo)).clip(0, 1)
    rgb = np.stack([img**0.7, img**1.6, 0.35 * img + 0.5 * img * (1 - img)], axis=-1)
    im = Image.fromarray((rgb.clip(0, 1) * 255).astype(np.uint8)).resize((1200, h))
    d = ImageDraw.Draw(im)
    for hz in (100, 300, 1000, 3000, 10000):
        y = h * (1 - np.log2(hz / 40) / top)
        d.line([(0, y), (12, y)], fill="white")
        d.text((16, y - 6), f"{hz} Hz", fill="white")
    if rpm_track:
        track = np.array(rpm_track)
        for order in (6, 12, 18):
            pts = [(a / t[-1] * 1200, h * (1 - np.log2(max(order * r / 60, 40) / 40) / top)) for a, r in track[:: max(1, len(track) // 300)]]
            d.line(pts, fill=(90, 255, 160), width=1)
    d.text((1190 - 7 * len(title), 6), title, fill="white")
    im.save(path, quality=92)


def entry(name: str, value, ok: bool, want: str) -> dict:
    return {"check": name, "value": value if isinstance(value, str) else round(float(value), 3), "want": want, "ok": bool(ok)}


def limiter(t: np.ndarray, rpm: np.ndarray, x: np.ndarray) -> list[dict]:
    """A pedal held on the limiter in neutral: ordinary cuts, and between them the rare deep fall.

    The ranges of the ordinary cuts come from the plateaus of four Aventadors (an unpublished file):
    LP 700-4 L_PY_6CnYudWM_0051, SV L_dxvKZCh3Qwo_0009 and L_F5Oywe3ABdI_0037, SVJ L_tPVLYZD5kFg_0080. Slower and
    deeper figures from the same clips, and from B_hNiOt5UFZd0_0139, are strokes of the pedal. The deep fall
    follows the slow phase of the SVJ clip, down to about 6,500 rpm; how rare it is was Maxim's choice by ear.
    """
    tops = np.flatnonzero((rpm[1:-1] > rpm[:-2]) & (rpm[1:-1] >= rpm[2:]) & (rpm[1:-1] > 8650)) + 1
    if len(tops) < 8:
        return [entry("limiter: cuts", len(tops), False, ">= 8 in 3.2 s")]
    gaps = np.diff(t[tops])
    falls = np.array([rpm[a] - rpm[a:b].min() for a, b in zip(tops[:-1], tops[1:])])
    deep = falls > 1200
    plain = gaps[~deep]
    # Between two deep falls lie at least ten ordinary cuts, so 3.2 s hold two of them at most.
    out = [entry("limiter: deep falls in 3.2 s", int(deep.sum()), deep.sum() <= 2, "<= 2")]
    if deep.any():
        low = 8700 - falls[deep]
        out.append(entry("limiter: revs at the bottom of a deep fall", low.min(), low.min() >= 5800, ">= 5800 rpm (real car: about 6,500)"))
        out.append(entry("limiter: length of a deep fall", gaps[deep].max(), gaps[deep].max() <= 0.75, "<= 0.75 s"))
    if len(plain) < 6:
        return [*out, entry("limiter: ordinary cuts", len(plain), False, ">= 6")]
    # Revs that hang under the limiter are a frozen pitch: 275 rpm was heard as one.
    fall, spread = falls[~deep].mean(), plain.std() / plain.mean()
    # Swing of the level over 8 ms from one top to the next. Measured like this, the recordings give 3 to 9 dB and our
    # listener in the hall about 8. This clip comes from a dry microphone, where the same cuts give 12; the
    # version that listeners called soft and wobbly gave 6.7 here. The range is our choice, for this microphone.
    level = 10 * np.log10(np.convolve(x**2, np.ones(384) / 384, "same") + 1e-12)
    spans = [level[int((t[a] - 0.02) * RATE):int((t[b] + 0.02) * RATE)] for a, b, d in zip(tops[:-1], tops[1:], deep) if not d]
    dip = np.median([np.percentile(v, 90) - np.percentile(v, 8) for v in spans])
    return [
        *out,
        entry("limiter: ordinary cuts per second", 1 / plain.mean(), 5.5 <= 1 / plain.mean() <= 8.5, "5.5 .. 8.5 (real cars: 6.0 to 7.7)"),
        entry("limiter: fall of the revs in them, mean", fall, 320 <= fall <= 700, "320 .. 700 rpm (real cars: 340 to 670)"),
        entry("limiter: their unevenness", spread, 0.05 <= spread <= 0.45, "0.05 .. 0.45 (real cars: 0.09 to 0.41)"),
        entry("limiter: dip of the level in them", dip, 9 <= dip <= 15, "9 .. 15 dB on the dry microphone"),
    ]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--input", type=Path)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--refs-only", action="store_true")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)

    refs = {}
    for f in sorted((ROOT / "refs/audio").glob("*.wav")):
        rate, x = read(f)
        mono = x.mean(axis=1)
        refs[f.stem] = {"rate": rate, "seconds": round(len(mono) / rate, 1), "channels": x.shape[1], "tilt_db_oct": round(tilt(mono, rate), 2)}
        picture(mono, rate, a.out / f"{f.stem}.jpg", f.stem)
    print(json.dumps(refs, indent=2))
    if a.refs_only:
        return

    checks: list[dict] = []

    def check(name: str, value, ok: bool, want: str):
        checks.append(entry(name, value, ok, want))

    clips = {}
    for name in [*FILES, STRADA, *STEADY, LIMITER]:
        path = a.input / f"{name}.wav"
        if not path.exists() or not path.with_suffix(".json").exists():
            check(f"{name}: present", "missing", False, "WAV and JSON sidecar")
            continue
        rate, x = read(path)
        side = json.loads(path.with_suffix(".json").read_text(encoding="utf-8"))
        mono = x.mean(axis=1)
        clips[name] = (mono, side)
        check(f"{name}: sample rate", rate, rate == RATE, f"= {RATE}")
        check(f"{name}: finite", float(np.isfinite(x).all()), np.isfinite(x).all(), "= 1")
        peak = np.abs(x).max()
        check(f"{name}: peak", peak, 0.1 < peak < 0.999, "0.1 .. 0.999, no clipping")
        check(f"{name}: DC offset", abs(mono.mean()), abs(mono.mean()) < 0.005, "< 0.005")
        picture(mono, rate, a.out / f"{name}.jpg", name, side["rpm"])

    if "idle_850rpm" in clips:
        x, side = clips["idle_850rpm"]
        for order, least in ((6, 10.0), (3, 3.0)):
            v = order_prominence(x, RATE, side["rpm"], order)
            check(f"idle: order {order} prominence", v, v >= least, f">= {least} dB")
        v = loop_correlation(x, RATE)
        check("idle: loop correlation", v, v < 0.98, "< 0.98")
        rpm = np.array(side["rpm"])[:, 1]
        check("idle: mean rpm", rpm.mean(), abs(rpm.mean() - 850) < 40, "850 +- 40")
    if "dyno_pull_3rd_to_8500" in clips:
        x, side = clips["dyno_pull_3rd_to_8500"]
        for order, least in ((6, 12.0), (12, 8.0), (18, 5.0)):
            v = order_prominence(x, RATE, side["rpm"], order)
            check(f"dyno: order {order} prominence", v, v >= least, f">= {least} dB")
        targets = [refs[r]["tilt_db_oct"] for r in ("ref_svj_dyno_pull_nm2255", "ref_svj_dyno_300kmh_nm2255") if r in refs]
        v = tilt(x, RATE)
        if targets:
            check("dyno: spectral tilt", v, min(targets) - 1.5 <= v <= max(targets) + 1.5, f"{min(targets) - 1.5:.2f} .. {max(targets) + 1.5:.2f} dB/oct (references +- 1.5)")
        else:
            print("SKIPPED dyno: spectral tilt: the recordings it compares with are not in this copy")
        check("dyno: top rpm", max(r for _, r in side["rpm"]), max(r for _, r in side["rpm"]) >= 8400, ">= 8400")
        if STRADA in clips:
            lift = v - tilt(clips[STRADA][0], RATE)
            check("CORSA over STRADA brightness", lift, lift >= 0.7, ">= 0.7 dB/oct")
    if "corsa_isr_shifts" in clips:
        x, side = clips["corsa_isr_shifts"]
        env, dt = envelope(x, RATE)
        ups = [e["t"] for e in side["events"] if e["type"] == "upshift"]
        check("shifts: upshift count", len(ups), len(ups) >= 2, ">= 2")
        dips, barks = [], []
        for t in ups:
            k = int(t / dt)
            before = np.median(env[max(0, k - 40):k])
            cut = env[k:k + int(0.060 / dt)].min()
            after = env[k + int(0.030 / dt):k + int(0.160 / dt)].max()
            dips.append(20 * np.log10(cut / before))
            barks.append(20 * np.log10(after / before))
        # Single shifts scatter by 1.3 dB with the noise seed, so only their mean says anything.
        dip, bark = np.mean(dips), np.mean(barks)
        check("shifts: torque-cut dip, mean", dip, -10 < dip < -2.5, "-10 .. -2.5 dB inside 60 ms (real car: about -3)")
        check("shifts: re-light bark, mean", bark, -1 < bark < 4.1, "-1 .. +4.1 dB inside 160 ms (real car: at most about +2)")
    if "free_rev_blips" in clips:
        x, side = clips["free_rev_blips"]
        env, dt = envelope(x, RATE, 2)
        lifts = [e["t"] for e in side["events"] if e["type"] == "lift"]
        pops = 0
        for t in lifts:
            seg = env[int(t / dt):int((t + 1.2) / dt)]
            if len(seg) > 60:
                # Distinct bangs: at least 6 dB over the local level and 20 ms apart.
                local = np.array([np.median(seg[max(0, i - 25):i + 26]) for i in range(len(seg))])
                pops += len(find_peaks(seg / (local + 1e-9), height=2.0, distance=int(0.020 / dt))[0])
        per_lift = pops / max(1, len(lifts))
        check("blips: distinct overrun bangs per lift", per_lift, 3 <= per_lift <= 25, "3 .. 25")

    for name, target in STEADY.items():
        if name in clips:
            x, side = clips[name]
            rpm = np.array(side["rpm"])[:, 1]
            check(f"{name}: rpm", rpm.mean(), abs(rpm.mean() / target - 1) < 0.08, f"{target} +- 8 %")
            check(f"{name}: rpm wander", np.ptp(rpm) / rpm.mean(), 0.005 < np.ptp(rpm) / rpm.mean() < 0.06, "0.005 .. 0.06 of the revs")
            v = drone(x, RATE, rpm.mean())
            check(f"{name}: order 1.5 drone", v, v <= -5, "<= -5 dB under the strongest firing order")
    if LIMITER in clips:
        t, rpm = np.array(clips[LIMITER][1]["rpm"]).T
        now = (t > 1.8) & (t < 5)
        checks += limiter(t[now], rpm[now], clips[LIMITER][0])

    ok = all(c["ok"] for c in checks)
    (a.out / "report.json").write_text(json.dumps({"pass": ok, "checks": checks, "references": refs}, indent=2), encoding="utf-8")
    for c in checks:
        print(f"{'ok  ' if c['ok'] else 'FAIL'} {c['check']:40} {c['value']!s:>10}   want {c['want']}")
    print("PASS" if ok else "FAIL")
    sys.exit(not ok)


if __name__ == "__main__":
    main()
