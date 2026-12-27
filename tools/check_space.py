"""Gate for the listener: head model, hall, car body, motion and bass (crates/svj-audio/src/space).

  python tools/check_space.py --out artifacts/space_report            # builds, probes, checks, plots
  python tools/check_space.py --out ... --probes DIR                  # reuse existing probe files

`svj-space` renders impulses, tones and engine tapes through the listener; this script measures them.
Each threshold carries its reason in `want`. Takes about a minute.
"""
import argparse
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from scipy.signal import butter, csd, hilbert, sosfiltfilt, stft, welch

ROOT = Path(__file__).resolve().parent.parent
RATE = 48_000
OCTAVES = [63, 125, 250, 500, 1000, 2000, 4000, 8000]
# Broadside level difference between the ears of human heads in free field: middle of the range of
# Feddersen et al. 1957, Shaw 1974 and Shaw & Vaillancourt 1985, rounded, with its spread.
HUMAN_ILD = {250: (2, 2.5), 500: (4.5, 3), 1000: (7, 3.5), 2000: (10, 4.5), 4000: (14, 5.5), 8000: (18, 6)}


def db(x):
    return 20 * np.log10(np.abs(x) + 1e-12)


def band(x, lo, hi, order=4):
    nyquist = RATE / 2 * 0.98
    if lo <= 0:
        sos = butter(order, hi, "low", fs=RATE, output="sos")
    elif hi >= nyquist:
        sos = butter(order, lo, "high", fs=RATE, output="sos")
    else:
        sos = butter(order, [lo, hi], "band", fs=RATE, output="sos")
    return sosfiltfilt(sos, x, axis=0)


def rms(x):
    return float(np.sqrt(np.mean(np.square(x))))


class Report:
    def __init__(self, probes: Path, out: Path):
        self.probes, self.out = probes, out
        self.facts = json.loads((probes / "probe.json").read_text())
        self.checks: list[dict] = []
        self.tables: dict = {}

    def load(self, name: str, parts: int = 1) -> np.ndarray:
        """(samples, ears), or (parts, samples, ears)."""
        x = np.fromfile(self.probes / f"{name}.f32", dtype="<f4").astype(np.float64).reshape(-1, 2)
        assert np.isfinite(x).all(), name
        return x if parts == 1 else x.reshape(parts, -1, 2)

    def check(self, name: str, value: float, ok: bool, want: str):
        self.checks.append({"check": name, "value": round(float(value), 3), "ok": bool(ok), "want": want})

    def save(self, fig, name: str):
        fig.savefig(self.out / f"{name}.jpg", dpi=110, pil_kwargs={"quality": 92})


def axes(rows: int, cols: int, size, title: str):
    fig = plt.Figure(figsize=size, layout="constrained")
    fig.suptitle(title, fontsize=12)
    ax = np.atleast_1d(fig.subplots(rows, cols)).ravel()
    for a in ax:
        a.grid(alpha=0.25)
        a.spines[["top", "right"]].set_visible(False)
    return fig, ax


def spectrum(ir: np.ndarray, n: int = 8192):
    return np.fft.rfftfreq(n, 1 / RATE), np.fft.rfft(ir, n, axis=-2)


def octave_level(f, h, centre, width=1.0):
    at = (f >= centre * 2 ** (-width / 2)) & (f < centre * 2 ** (width / 2))
    return 10 * np.log10(np.mean(np.abs(h[..., at, :]) ** 2, axis=-2) + 1e-20)


def delay_between(ir: np.ndarray, hi: float) -> float:
    """How much later the left ear hears it, ms, by cross-correlation of the band up to `hi`."""
    up = 8
    n = len(ir)
    size = 2 * n
    f = np.fft.rfftfreq(size, 1 / RATE)
    keep = np.exp(-((f / hi) ** 4)) * (f > 100)
    spec = np.fft.rfft(ir, size, axis=0) * keep[:, None]
    cross = np.fft.irfft(spec[:, 0] * np.conj(spec[:, 1]), size * up)
    lag = np.fft.fftfreq(size * up, 1 / (size * up)) / (RATE * up) * 1000
    near = np.abs(lag) < 1.2
    return float(lag[near][np.argmax(cross[near])])


def head(r: Report):
    a = r.facts["head_radius"] / r.facts["sound"] * 1000
    around = r.load("head_azimuth", 72)
    deg = np.arange(72) * 5
    low = np.array([delay_between(ir, 700) for ir in around])
    high = np.array([delay_between(band(ir, 1800, 1e6), 9000) for ir in around])
    lateral = np.arcsin(np.sin(np.radians(deg)))
    woodworth, kuhn = a * (lateral + np.sin(lateral)), 3 * a * np.sin(lateral)
    f, h = spectrum(around)
    ild = {c: octave_level(f, h, c, 0.5) for c in HUMAN_ILD}
    ild = {c: v[:, 1] - v[:, 0] for c, v in ild.items()}

    r.check("ITD at 90 deg, ms", high[18], 0.60 <= high[18] <= 0.76, "0.60 .. 0.76: adult heads measure 0.62-0.74")
    err = rms(high - woodworth)
    r.check("ITD against Woodworth, rms ms", err, err < 0.06, "< 0.06: about the spread between people")
    ratio = low[18] / high[18]
    r.check("ITD low over high frequencies", ratio, 1.05 < ratio < 1.55, "1.05 .. 1.55: Kuhn 1977 finds up to 1.5")
    for c, (mean, spread) in HUMAN_ILD.items():
        r.check(f"ILD at 90 deg, {c} Hz, dB", ild[c][18], abs(ild[c][18] - mean) <= spread, f"{mean} +- {spread}: measured human heads")

    over = r.load("head_median", 36)
    f, h = spectrum(over)
    third = np.geomspace(200, 14_000, 60)
    level = np.stack([octave_level(f, h, c, 1 / 3).mean(axis=1) for c in third], axis=1)
    front_back = level[0] - level[18]
    top = front_back[(third > 3000) & (third < 12000)].mean()
    r.check("front over back, 3-12 kHz, dB", top, 4 <= top <= 14, "4 .. 14: the pinna shades sound from behind")
    mid = front_back[(third > 700) & (third < 1300)].mean()
    r.check("front over back, 0.7-1.3 kHz, dB", mid, -6 <= mid <= -1.5, "-6 .. -1.5: Blauert's rear band at 1 kHz")
    fine = 10 * np.log10(np.abs(h[..., 0]) ** 2 + 1e-20)
    window = (f > 4500) & (f < 12_500)
    notch = [f[window][np.argmin(fine[(e // 10) % 36][window])] for e in (-40, -20, 0, 20, 40)]
    r.check("concha notch, level, Hz", notch[2], 6500 < notch[2] < 9000, "6.5 .. 9 kHz for a source at ear height")
    r.check("concha notch climbs with elevation", min(np.diff(notch)), min(np.diff(notch)) > 200, "> 200 Hz per 20 deg from -40 to +40")
    bass = [octave_level(f, h, c, 1).mean(axis=1) for c in (63, 125)]
    swing = max(np.ptp(b) for b in bass)
    r.check("bass change with head direction, dB", swing, swing < 1.0, "< 1: a head is small against these waves")

    near = r.load("head_near", 6)
    f, h = spectrum(near)
    low_ild = octave_level(f, h, 250, 1)
    low_ild = low_ild[:, 1] - low_ild[:, 0]
    r.check("ILD at 250 Hz from 0.25 m, dB", low_ild[0], 5 <= low_ild[0] <= 14, "5 .. 14: Brungart & Rabinowitz 1999, near field")
    r.check("ILD at 250 Hz from 4 m, dB", low_ild[5], low_ild[5] < 3.5, "< 3.5: almost none left far away")

    speakers = r.load("speakers_right")
    lag = abs(delay_between(speakers, 700))
    r.check("loudspeakers: ear delay, ms", lag, lag < 0.02, "0: the room brings its own")
    f1, h1 = spectrum(speakers)
    tilt = np.ptp([octave_level(f1, h1, c, 1)[1] for c in (125, 500, 1000, 2000, 4000, 8000)])
    behind = np.ptp([octave_level(f1, h1, c, 1)[0] for c in (125, 500, 1000, 2000, 4000, 8000)])
    r.check("loudspeakers: tone, dB", max(tilt, behind), max(tilt, behind) < 2.5, "< 2.5 across octaves: no head filter")

    fig, ax = axes(2, 3, (16, 9), "Head model against published values")
    order = np.argsort((deg + 180) % 360)
    x = ((deg + 180) % 360 - 180)[order]
    ax[0].plot(x, high[order], label="ours, above 1.8 kHz")
    ax[0].plot(x, low[order], label="ours, below 700 Hz")
    ax[0].plot(x, woodworth[order], "k--", lw=1, label="Woodworth sphere")
    ax[0].plot(x, kuhn[order], "k:", lw=1, label="Kuhn, low-frequency limit")
    ax[0].set(title="Interaural time difference", xlabel="azimuth, deg (right positive)", ylabel="ms")
    for c, v in ild.items():
        ax[1].plot(x, v[order], label=f"{c} Hz")
    ax[1].set(title="Interaural level difference", xlabel="azimuth, deg", ylabel="dB, right over left")
    cs = list(HUMAN_ILD)
    ax[2].errorbar(cs, [HUMAN_ILD[c][0] for c in cs], [HUMAN_ILD[c][1] for c in cs], fmt="ko", capsize=4, label="human heads")
    ax[2].plot(cs, [ild[c][18] for c in cs], "-o", label="ours")
    ax[2].set(title="Level difference, source at 90 deg", xscale="log", xlabel="Hz", ylabel="dB")
    ax[3].plot(third, level[0] - level.mean(axis=0), label="front")
    ax[3].plot(third, level[9] - level.mean(axis=0), label="above")
    ax[3].plot(third, level[18] - level.mean(axis=0), label="behind")
    ax[3].plot(third, level[27] - level.mean(axis=0), label="below")
    ax[3].set(title="Median plane, against its own mean", xscale="log", xlabel="Hz", ylabel="dB")
    # Raw spectra: smoothing would hide the notches.
    show = (f > 3000) & (f < 16_000)
    fm, hm = spectrum(over)
    image = 10 * np.log10(np.abs(hm[:, show, 0]) ** 2 + 1e-20)
    image -= np.median(image)
    m = ax[4].pcolormesh(np.arange(36) * 10, fm[show] / 1000, image.T, vmin=-18, vmax=10, cmap="magma", shading="auto")
    ax[4].set(title="Median plane: 0 front, 90 above, 180 behind", xlabel="deg", ylabel="kHz")
    fig.colorbar(m, ax=ax[4], label="dB")
    for i, d in enumerate([0.25, 0.35, 0.5, 1, 2, 4]):
        v = [octave_level(f, h[i : i + 1], c, 0.5)[0] for c in third]
        ax[5].plot(third, [b[1] - b[0] for b in v], label=f"{d} m")
    ax[5].set(title="Source at 90 deg, by distance", xscale="log", xlabel="Hz", ylabel="dB between ears")
    for a in (ax[0], ax[1], ax[2], ax[3], ax[5]):
        a.legend(fontsize=8)
    r.save(fig, "01_head")


def images(r: Report, spot: str) -> dict[str, float]:
    """Arrival time of each wall echo of the left pipe, ms, from the hall's dimensions alone."""
    lo, hi, tip, ear = (np.array(v, float) for v in (*[r.facts["hall"][k] for k in ("lo", "hi")], r.facts["tip"], r.facts[f"spot_{spot}"]))
    out = {}
    for name, axis, plane in (("left", 0, hi[0]), ("right", 0, lo[0]), ("front", 2, hi[2]), ("back", 2, lo[2]), ("roof", 1, hi[1])):
        for floor in (False, True):
            p = tip.copy()
            if floor:
                p[1] = -p[1]
            p[axis] = 2 * plane - p[axis]
            out[name + ("+floor" if floor else "")] = float(np.linalg.norm(p - ear)) / r.facts["sound"] * 1000
    return out


def decay_curve(x: np.ndarray) -> np.ndarray:
    energy = np.cumsum((x**2).sum(axis=1)[::-1])[::-1]
    return 10 * np.log10(energy / energy[0] + 1e-20)


def t60(x: np.ndarray, top=-5.0, bottom=-30.0) -> float:
    curve = decay_curve(x)
    a, b = np.argmax(curve < top), np.argmax(curve < bottom)
    slope = np.polyfit(np.arange(a, b) / RATE, curve[a:b], 1)[0]
    return -60 / slope


def hall(r: Report):
    late_error = []
    fig, ax = axes(2, 3, (16, 9), "Hall: 31 x 33 x 10 m")
    for i, spot in enumerate(("rear", "side", "front", "quarter")):
        ir = r.load(f"walls_{spot}")
        # Shadowed echoes are dull: a bank of mid frequencies finds dull and bright ones alike.
        env = np.abs(hilbert(band(ir, 300, 6000), axis=0)).max(axis=1)
        for name, ms in images(r, spot).items():
            at = int(ms / 1000 * RATE)
            k = at - 40 + int(np.argmax(env[at - 40 : at + 41]))
            late_error.append(abs(k - at) / RATE * 1000)
        if spot == "rear":
            t = np.arange(len(env)) / RATE * 1000
            ax[0].plot(t, db(env), lw=0.7)
            for name, ms in images(r, spot).items():
                ax[0].axvline(ms, color="tab:red", lw=0.8, alpha=0.6)
                ax[0].text(ms, -28 - 4 * (len(name) % 4), name, rotation=90, fontsize=7, va="top")
            ax[0].set(title="Wall echoes behind the car; red = geometry", xlabel="ms", ylabel="dB", xlim=(30, 150), ylim=(-90, -25))
    r.check("wall echoes off their geometric time, ms", max(late_error), max(late_error) < 0.7, "< 0.7 at 4 places x 10 echoes: half an ear delay")

    tail = r.load("late")
    want = np.interp(np.log(OCTAVES), np.log(r.facts["hall"]["centres"]), r.facts["hall"]["t60"])
    got = [t60(band(tail, c / 2**0.5, c * 2**0.5, 3)) for c in OCTAVES]
    worst = max(abs(g / w - 1) for g, w in zip(got, want))
    r.check("decay time against Sabine, worst octave", worst, worst < 0.2, "< 20 %: from the hall's own surfaces")
    ratio = np.mean(got[:2]) / np.mean(got[3:5])
    r.check("decay below 180 Hz over mids", ratio, 1.6 <= ratio <= 3.2, "1.6 .. 3.2: bass blooms in a hard hall, longer turns to mud")
    r.tables["t60_s"] = dict(zip(map(str, OCTAVES), np.round(got, 2).tolist()))
    ax[1].plot(OCTAVES, want, "k--", label="Sabine from surfaces")
    ax[1].plot(OCTAVES, got, "-o", label="measured tail")
    ax[1].set(title="Decay time", xscale="log", ylim=(0, None), xlabel="Hz", ylabel="T60, s")

    # Abel & Huang 2006: share of samples outside one deviation in 20 ms, 1 = Gaussian.
    full = r.load("late").mean(axis=1)
    size = int(0.020 * RATE)
    win = np.hanning(size)
    win /= win.sum()
    times, density = [], []
    for at in range(0, int(0.6 * RATE), size // 4):
        seg = full[at : at + size]
        sigma = np.sqrt((win * seg**2).sum()) + 1e-15
        times.append((at + size / 2) / RATE * 1000)
        density.append((win * (np.abs(seg) > sigma)).sum() / 0.3173)
    dense = next(t for t, d in zip(times, density) if t > 15 and d > 0.9)
    r.check("tail turns to noise after, ms", dense, dense < 90, "< 90: at 0.9 echo density single echoes stop being heard")
    ax[2].plot(times, density)
    ax[2].axhline(1, color="k", ls="--", lw=1)
    ax[2].set(title="Echo density of the tail, 1 = noise", xlabel="ms", xlim=(0, 400))

    # A mode that outlives its neighbours stands out of a late slice of the tail.
    stand = []
    for start in (0.4, 0.9):
        seg = full[int(start * RATE) : int((start + 1.0) * RATE)] * np.hanning(RATE)
        p = np.abs(np.fft.rfft(seg)) ** 2
        local = np.array([p[max(0, i - 60) : i + 61].mean() for i in range(len(p))])
        rel = 10 * np.log10(p / local + 1e-20)
        stand.append(rel[60:6000].max())
        if start == 0.9:
            ax[3].plot(np.arange(len(p))[20:6000], 10 * np.log10(p / p[60:300].mean() + 1e-20)[20:6000], lw=0.4)
    r.check("strongest mode over its neighbours, dB", max(stand), max(stand) < 13.5, "< 13.5: 6,000 bins of pure noise peak near 10-12")
    ax[3].set(title="Tail spectrum, 0.9-1.9 s", xscale="log", xlabel="Hz", ylabel="dB")
    seg = full[int(0.1 * RATE) : int(1.1 * RATE)] * np.exp(np.arange(RATE) / RATE * 4)
    seg = band(seg[:, None], 500, 1e6)[:, 0]
    ac = np.fft.irfft(np.abs(np.fft.rfft(seg, 2 * RATE)) ** 2)[: RATE // 2]
    again = np.abs(ac[int(0.004 * RATE) :]).max() / ac[0]
    r.check("tail repeats itself, correlation", again, again < 0.15, "< 0.15 at any lag of 4-500 ms: no flutter")

    # Signed: two ears in opposite phase would be the hollow sound this must avoid.
    f, pxy = csd(tail[: 2 * RATE, 0], tail[: 2 * RATE, 1], RATE, nperseg=2048, noverlap=1536)
    pl = welch(tail[: 2 * RATE, 0], RATE, nperseg=2048, noverlap=1536)[1]
    pr = welch(tail[: 2 * RATE, 1], RATE, nperseg=2048, noverlap=1536)[1]
    gamma = np.real(pxy) / np.sqrt(pl * pr)
    low, high = gamma[(f > 25) & (f < 100)].mean(), np.abs(gamma[(f > 1500) & (f < 8000)]).mean()
    r.check("tail: ears in phase below 100 Hz", low, low > 0.9, "> 0.9: the ears are 1/20 of a wave apart")
    r.check("tail: ears agree above 1.5 kHz", high, high < 0.3, "< 0.3: a diffuse field, wide and outside the head")
    ax[4].plot(f, gamma, label="ours")
    ax[4].plot(f, np.sinc(2 * f * 0.19 / r.facts["sound"]), "k--", lw=1, label="diffuse field, points 19 cm apart")
    ax[4].set(title="Likeness of the two ears in the tail", xscale="log", xlim=(30, 10_000), xlabel="Hz")

    for spot in ("rear", "front"):
        ir = r.load(f"full_{spot}")
        ax[5].plot(np.arange(len(ir)) / RATE, decay_curve(ir), label=f"{spot}, all sources")
    direct, everything = r.load("outdoors_quarter"), r.load("full_quarter")
    room_share = 10 * np.log10(((everything**2).sum() - (direct**2).sum()) / (direct**2).sum())
    r.check("room against direct and floor at 8 m, dB", room_share, -6 <= room_share <= 4, "-6 .. 4: past the critical distance of this hall, 6.8 m, with the pipes facing away")
    ax[5].set(title="Energy decay", xlabel="s", ylabel="dB", ylim=(-70, 2), xlim=(0, 3))
    for a in (ax[1], ax[4], ax[5]):
        a.legend(fontsize=8)
    r.save(fig, "02_hall")


def body(r: Report):
    f, h = spectrum(r.load("deck", 5))
    lid = np.array([octave_level(f, h, c).mean(axis=1) for c in OCTAVES])
    gain = lid[:, 4] - lid[:, 0]
    r.check("deck opens, heard from behind, 250 Hz, dB", gain[2], 2 <= gain[2] <= 10, "2 .. 10: long waves get out of the shut bay too")
    r.check("deck opens, heard from behind, 4 kHz, dB", gain[6], 10 <= gain[6] <= 26, "10 .. 26: short ones were shut in")
    r.check("deck opens steadily", np.diff(lid.mean(axis=0)).min(), np.diff(lid.mean(axis=0)).min() > 0, "> 0 at every quarter of the way")
    f, h = spectrum(r.load("doors", 3))
    door = np.array([octave_level(f, h, c).mean(axis=1) for c in OCTAVES])
    change = np.abs(door[:, 2] - door[:, 0]).max()
    r.check("raised doors shade the scoops ahead, dB", change, 1.5 <= change <= 20, "1.5 .. 20: audible, not a mute")

    names = ("dry", "off", "on", "cabin")
    levels = {}
    for name, file in zip(names, ("dry_hold", "ears_off_hold", "ears_on_hold", "ears_cabin_hold")):
        fr, p = welch(r.load(file)[RATE // 2 :], RATE, nperseg=8192, axis=0)
        levels[name] = [10 * np.log10(p[(fr > c / 2**0.5) & (fr < c * 2**0.5)].sum() + 1e-20) for c in OCTAVES]
    through = np.array(levels["cabin"]) - np.array(levels["dry"])
    boom = through[:3].mean() - through[5:7].mean()
    r.check("cabin walls: bass over 2-4 kHz, dB", boom, 9 <= boom <= 30, "9 .. 30: walls pass long waves more easily")
    shut, wide = (spectrum(r.load(f"cabin_{s}_intakes")[:RATE // 4])[1] for s in ("shut", "open"))
    fr = np.fft.rfftfreq(8192, 1 / RATE)
    opened = octave_level(fr, wide, 4000).mean() - octave_level(fr, shut, 4000).mean()
    r.check("cabin: doors open, 4 kHz, dB", opened, 4 <= opened <= 25, "4 .. 25: treble comes in with the doors")
    # The bay's clatter must stay behind the bulkhead: the seat hears combustion and induction.
    bay, bay_open, pipe = (spectrum(r.load(n)[: RATE // 4])[1] for n in ("cabin_shut_bay", "cabin_open_bay", "cabin_shut_tips"))
    for hz, low, high in ((1000, -26, -16), (4000, -36, -24)):
        through_ = octave_level(fr, bay, hz).mean()
        r.check(f"cabin: engine bay through the bulkhead, {hz} Hz, dB", through_, low <= through_ <= high, f"{low} .. {high} re 1 m outdoors: 15 dB of build-up in the bay, less 31-39 of wall and 4 of lining")
    shut_off = octave_level(fr, bay_open, 4000).mean() - octave_level(fr, bay, 4000).mean()
    r.check("cabin: a shut door keeps the bay out, 4 kHz, dB", shut_off, 6 <= shut_off <= 20, "6 .. 20: a door one can hear closing")
    lead = octave_level(fr, pipe, 500).mean() - octave_level(fr, bay, 500).mean()
    r.check("cabin: combustion over clatter, 500 Hz, dB", lead, lead > 6, "> 6: below 500 Hz a cabin hears the structure")

    # One held note, 48 places on a 6 m ring; 0 deg is ahead of the car, 180 behind.
    ring = r.load("ring", 48)[:, RATE // 3 :]
    deg = np.arange(48) * 7.5
    fr, p = welch(ring, RATE, nperseg=4096, axis=1)
    bands = {"40-200 Hz": (40, 200), "200-800 Hz": (200, 800), "0.8-3 kHz": (800, 3000), "3-10 kHz": (3000, 10_000), "all": (30, 16_000)}
    level = {k: 10 * np.log10(p[:, (fr >= a) & (fr < b)].sum(axis=(1, 2)) + 1e-20) for k, (a, b) in bands.items()}
    total = level["all"]
    peak = deg[np.argmax(total)]
    r.check("loudest place on the ring, deg", peak, 120 <= peak <= 240, "120 .. 240: behind the car")
    whole = np.abs(np.fft.rfft(r.load("ring_impulse", 48), axis=1)) ** 2
    fw = np.fft.rfftfreq(r.load("ring_impulse", 48).shape[1], 1 / RATE)
    even = {k: 10 * np.log10(whole[:, (fw >= a) & (fw < b)].sum(axis=(1, 2))) for k, (a, b) in bands.items()}
    treble = even["3-10 kHz"]
    r.check("treble behind over ahead, dB", treble[21:28].mean() - treble[[46, 47, 0, 1, 2]].mean(), 8 <= treble[21:28].mean() - treble[[46, 47, 0, 1, 2]].mean() <= 30, "8 .. 30: pipes beam backwards and the car is in the way")
    bass_swing = np.ptp(even["40-200 Hz"])
    r.check("bass round the car, highest to lowest, dB", bass_swing, bass_swing <= 8, "<= 8: 3.5 dB of it is distance to the pipes")
    step = max(np.abs(np.diff(np.append(total, total[0]))).max(), 0)
    r.check("largest step between places 7.5 deg apart, dB", step, step < 5.0, "< 5: a held tone varies by 5.6 dB rms from place to place in a hall (Schroeder)")

    far = r.load("distance", 5)[:, RATE // 3 :]
    loud = 10 * np.log10((far**2).mean(axis=(1, 2)))
    r.check("1 m to 8 m behind, dB", loud[0] - loud[3], 9 <= loud[0] - loud[3] <= 17, "9 .. 17: 18 outdoors, less in a hall")

    fig, ax = axes(2, 2, (15, 9), "Car body, openings and distance")
    for k, v in even.items():
        ax[0].plot(deg, v - max(v), label=k)
    ax[0].plot(deg, total - max(total), "k:", label="engine held at 4,150 rpm")
    ax[0].set(title="All sources on a 6 m ring", xlabel="deg (0 ahead of the car, 180 behind)", ylabel="dB under its own maximum")
    for i, k in enumerate((0, 25, 50, 75, 100)):
        ax[1].plot(OCTAVES, lid[:, i], "-o", ms=3, label=f"deck {k} % open")
    ax[1].set(title="Engine bay from behind", xscale="log", xlabel="Hz", ylabel="dB")
    ref = np.array(levels["dry"])
    for k in names[1:]:
        ax[2].plot(OCTAVES, np.array(levels[k]) - ref, "-o", ms=3, label={"off": "behind, room off", "on": "behind, room on", "cabin": "driver's seat"}[k])
    ax[2].set(title="What the space does to the dry engine, 4,150 rpm", xscale="log", xlabel="Hz", ylabel="dB")
    ax[3].plot([1, 2, 4, 8, 12], loud - loud[0], "-o", label="ours, room on")
    ax[3].plot([1, 2, 4, 8, 12], -20 * np.log10([1, 2, 4, 8, 12]), "k--", label="point source outdoors")
    ax[3].set(title="Walking away from the pipes", xscale="log", xlabel="m", ylabel="dB")
    for a in ax:
        a.legend(fontsize=8)
    r.save(fig, "03_body")


def pitch(x: np.ndarray) -> np.ndarray:
    """Deviation of a 1 kHz tone, cents, every millisecond."""
    z = hilbert(band(x, 700, 1300, 3), axis=0)
    # Phase of the louder ear; the other can pass through interference.
    phase = np.unwrap(np.angle(z[:, 0] + z[:, 1]))
    freq = np.gradient(phase) * RATE / (2 * np.pi)
    freq = band(freq[:, None], 0, 120, 2)[:, 0]
    return 1200 * np.log2(np.clip(freq, 500, 2000) / 1000)[RATE // 4 : -RATE // 4 : RATE // 1000]


def fringes(x: np.ndarray) -> np.ndarray:
    """Pattern that travels over the spectrum in time, dB rms in four octaves from 400 Hz: sixth-octave
    levels over 0.2 s without the octave's common level and without the slow course of the walk (4 s)."""
    f, _, z = stft(x, RATE, nperseg=4096, noverlap=2048)
    power = np.abs(z) ** 2
    centre = 400 * 2 ** (np.arange(49) / 12)
    level = db(np.sqrt([power[(f >= c * 2 ** (-1 / 12)) & (f < c * 2 ** (1 / 12))].mean(axis=0) for c in centre]))[:, 4:-4]

    def smooth(v, n):
        return np.convolve(np.pad(v, n, mode="edge"), np.ones(2 * n + 1) / (2 * n + 1), "valid")

    level = np.apply_along_axis(smooth, 1, level, 2)
    level = level - np.apply_along_axis(smooth, 1, level, 45)
    level = level - np.apply_along_axis(smooth, 0, level, 6)
    return np.array([level[k : k + 12].std() for k in (0, 12, 24, 36)])


def motion(r: Report):
    # Two places that sound alike beat, and as the listener walks the beats sweep like a passing aircraft.
    plain = fringes(np.random.default_rng(1).uniform(-1, 1, 20 * RATE))
    for name, most, real in (("bay", 0.8, "0.1 for a real bay of that size, 1.1-1.7 for two copies"), ("scoops", 1.0, "0.2 for real scoops, which are 15-20 dB under the pipes"), ("pipes", 1.7, "1.1-1.4 for two real pipes over a mirror")):
        got = np.sqrt(np.maximum(fringes(r.load(f"fringe_{name}")[:, 0]) ** 2 - plain**2, 0))
        r.tables.setdefault("fringes_db", {})[name] = np.round(got, 2).tolist()
        r.check(f"orbit: sweeping comb of the {name}, dB rms", got.max(), got.max() < most, f"< {most}: {real}")
    fig, ax = axes(3, 3, (17, 11), "Movement: four pure tones up to 720 Hz in, so anything above 2.5 kHz is a click")
    names = ("still", "fast_orbit", "cut", "fly", "seat", "openings", "switches")
    for a, name in zip(ax, names):
        x = r.load(f"move_{name}")
        settle, end = int(0.35 * RATE), -RATE // 20
        high = band(x, 2500, 1e6, 6)[:end]
        cut = high[settle : settle + (len(high) - settle) // 48 * 48]
        grain = np.sqrt((cut.reshape(-1, 48, 2) ** 2).mean(axis=1)).max(axis=1)
        clean = db(grain) - db(rms(x[settle:]))
        r.check(f"{name}: worst millisecond of click, dB", clean.max(), clean.max() < -50, "< -50 under the signal: masked by it")
        body_ = x[settle : settle + (len(x) - settle) // 480 * 480]
        env = db(np.sqrt((body_.reshape(-1, 480, 2) ** 2).mean(axis=(1, 2))))
        if name == "seat":
            jump = np.abs(env[3:] - env[:-3]).max()
            r.check("seat: largest change in 30 ms, dB", jump, jump < 5, "< 5: a crossfade, not a switch")
        if name != "still":
            y = r.load(f"move_{name}_levelled")
            hot = band(y, 2500, 1e6, 6)[settle:end]
            # The soft clip makes steady harmonics of its own; only what sticks out of them counts.
            g = np.sqrt((hot[: len(hot) // 48 * 48].reshape(-1, 48, 2) ** 2).mean(axis=1)).max(axis=1)
            over = db(g.max()) - db(rms(y[settle:]))
            r.check(f"{name}: the same, with level control, dB", over, over < -40, "< -40, soft clip included")
        t = np.arange(len(env)) * 0.01 + 0.35
        a.plot(t, env, label="level")
        a.plot(np.arange(len(clean)) * 0.001 + 0.35, clean, lw=0.6, label="above 2.5 kHz, re signal")
        a.set(title=name, ylim=(-120, 5), xlabel="s", ylabel="dB")
    for a, name, most in ((ax[7], "slow", 12), (ax[8], "fast", 45)):
        cents = pitch(r.load(f"pitch_{name}"))
        a.plot(np.arange(len(cents)) / 1000, cents)
        a.set(title=f"1 kHz tone, {name} orbit", xlabel="s", ylabel="cents")
        inside = np.percentile(np.abs(cents), 99)
        r.check(f"{name} orbit: pitch bend, cents", inside, inside <= most, f"<= {most}: the true Doppler shift is {'8' if name == 'slow' else 'about 80, held back to 40'}")
        wobble = rms((cents - np.convolve(cents, np.ones(120) / 120, "same"))[120:-120])
        r.check(f"{name} orbit: warble, cents rms", wobble, wobble < (1.5 if name == "slow" else 6), "< 1.5 slow, < 6 fast: the ear needs about 5 at these rates")
    ax[0].legend(fontsize=8)
    r.save(fig, "04_motion")


def bass(r: Report):
    bands = [(25, 50), (50, 100), (100, 200)]
    takes = {"dry source": "dry", "ears, room off": "ears_off", "ears, room on": "ears_on", "output, room off": "live_off", "output, room on": "live_on"}
    table: dict = {}
    fig, ax = axes(2, 3, (17, 9), "Bass: levels and decay after the lift")
    for col, clip in enumerate(("idle", "blip", "pull")):
        lift = r.facts[f"lift_{clip}"]
        for take, prefix in takes.items():
            x = r.load(f"{prefix}_{clip}")
            loud = slice(int(max(0, lift - 4) * RATE), int(lift * RATE)) if clip == "pull" else slice(int((lift - 0.35) * RATE), int(lift * RATE)) if clip == "blip" else slice(RATE // 2, None)
            total = 10 * np.log10((band(x, 25, 16_000)[loud] ** 2).mean() + 1e-20)
            row = {}
            for a, b in bands:
                y = band(x, a, b)
                level = 10 * np.log10((y[loud] ** 2).mean() + 1e-20)
                row[f"{a}-{b}"] = {"db": round(level, 1), "share_db": round(level - total, 1)}
            table.setdefault(clip, {})[take] = row
            if clip != "idle":
                y = band(x, 50, 200)
                env = np.convolve((y**2).mean(axis=1), np.ones(2400) / 2400, "same")
                curve = 10 * np.log10(env + 1e-20)
                t = np.arange(len(curve)) / RATE - lift
                ref = curve[(t > -0.3) & (t < 0)].max()
                ax[col].plot(t[::200], (curve - ref)[::200], label=take)
                # The overrun keeps feeding bass, so the hall shows in the gaps between its thumps.
                after = curve[(t > 0.1) & (t < 1.2)]
                row["after_lift_db"] = {f"{s} s": round(float(curve[(t > s - 0.1) & (t < s + 0.1)].mean() - ref), 1) for s in (0.5, 1.0, 1.4, 1.8) if s < t[-1]}
                row["gaps_db"] = round(float(np.percentile(after, 10) - np.percentile(after, 90)), 1)
        if clip != "idle":
            ax[col].set(title=f"{clip}: 50-200 Hz around the lift", xlabel="s after lift", ylabel="dB", xlim=(-0.5, 1.5 if clip == "pull" else 3), ylim=(-30, 20))
            ax[col].legend(fontsize=8)
        a = ax[3 + col]
        for take in takes:
            a.plot([35, 71, 141], [table[clip][take][f"{lo}-{hi}"]["share_db"] for lo, hi in bands], "-o", label=take)
        a.set(title=f"{clip}: share of the total level", xscale="log", xlabel="Hz", ylabel="dB")
        a.legend(fontsize=8)
    r.tables["bass"] = table
    for clip in ("blip", "pull"):
        for b in ("50-100", "100-200"):
            gain = table[clip]["ears, room on"][b]["share_db"] - table[clip]["dry source"][b]["share_db"]
            r.check(f"{clip}: bass share {b} Hz, space against dry, dB", gain, gain > 0.5, "> 0.5: floor and hall reinforce long waves")

    # The exhaust alone: what ground and hall add to its free-field level, and what stays after a stop.
    space: dict = {}
    for col, spot in enumerate(("rear", "quarter")):
        free, ground, hall_ = (r.load(f"tips_{p}_{spot}") for p in ("free", "ground", "hall"))
        gain = lambda x, a, b: 10 * np.log10((band(np.pad(x, ((RATE // 4, RATE // 4), (0, 0))), a, b, 3) ** 2).sum() / (band(np.pad(free, ((RATE // 4, RATE // 4), (0, 0))), a, b, 3) ** 2).sum())
        rows = [(25, 50), (50, 100), (100, 200), (500, 2000)]
        space[spot] = {k: {f"{a}-{b}": round(float(gain(x, a, b)), 1) for a, b in rows} for k, x in (("ground", ground), ("ground and hall", hall_))}
        for k, x in (("bass 50-200 Hz", band(hall_, 50, 200)), ("mids 0.5-2 kHz", band(hall_, 500, 2000))):
            curve = decay_curve(x)
            left = {f"{t} s": round(float(curve[int(t * RATE)]), 1) for t in (0.1, 0.3, 0.6, 1.0)}
            space[spot][f"level after a stop, {k}"] = left
            if spot == "quarter":
                ax[0].plot(np.arange(len(curve)) / RATE, curve, label=k)
        g = space[spot]["ground"]
        for b in ("25-50", "50-100"):
            r.check(f"{spot}: ground adds at {b} Hz, dB", g[b], 4 <= g[b] <= 6.1, "4 .. 6: a hard floor doubles the pressure of long waves")
        more = space[spot]["ground and hall"]["50-100"] - g["50-100"]
        least = 0.7 if spot == "rear" else 2.5
        r.check(f"{spot}: hall adds at 50-100 Hz, dB", more, least <= more <= 9, f">= {least}: {'3.3 m from the pipes direct sound leads' if spot == 'rear' else 'at 8.9 m the hall carries the bass'}")
        bloom = space[spot]["level after a stop, bass 50-200 Hz"]["0.6 s"] - space[spot]["level after a stop, mids 0.5-2 kHz"]["0.6 s"]
        r.check(f"{spot}: bass outlasts mids 0.6 s after a stop, dB", bloom, 5 <= bloom <= 22, "5 .. 22: it blooms, and is still gone within a second or two")
    # Sixth-octave level of one pipe with its floor echo over the pipe alone.
    at = 700 * 2 ** np.arange(0, 2.9, 1 / 12)
    for spot in ("rear", "quarter", "low"):
        f, over = spectrum(r.load(f"pipe_floor_{spot}"))
        under = spectrum(r.load(f"pipe_free_{spot}"))[1]
        comb = np.array([(octave_level(f, over, c, 1 / 6) - octave_level(f, under, c, 1 / 6)).mean() for c in at])
        depth = float(np.percentile(comb, 95) - np.percentile(comb, 5))
        space.setdefault(spot, {})["floor comb 0.7-5 kHz"] = {"depth_db": round(depth, 1), "mean_db": round(float(comb.mean()), 1)}
        r.check(f"{spot}: floor comb 0.7-5 kHz, dB", depth, depth < 7, "< 7 between dips and peaks: one clean mirror measures 8.5-9.6 here and colours like a fixed vowel")
    r.tables["space"] = space
    ax[0].set(title="After an abrupt stop, 8.9 m away", xlabel="s", ylabel="dB", xlim=(0, 2), ylim=(-50, 1))
    ax[0].legend(fontsize=8)

    # How far the thump of a full-throttle shift stands above the running engine.
    def thump(x):
        y = band(x, 25, 120)
        env = np.convolve((y**2).mean(axis=1), np.ones(1920) / 1920, "same")
        k = int(0.6 * RATE)  # the paddle, svj-space `shift`
        return 10 * np.log10(env[k : k + RATE // 2].max() / env[k - RATE // 2 : k - 1920].mean())

    jolt = {take: [thump(r.load(f"shift_{take}_{rpm}")) for rpm in (6900, 7200, 7500, 7800, 8100, 8400)] for take in ("microphone", "off", "on")}
    r.tables["shift_thump_db"] = {k: {"mean": round(float(np.mean(v)), 1), "min": round(float(min(v)), 1), "max": round(float(max(v)), 1)} for k, v in jolt.items()}
    more = float(np.mean(jolt["on"]) - np.mean(jolt["microphone"]))
    r.check("shift thump, mean of 6, against the microphone, dB", more, more < 1.5, "< 1.5: the space must not exaggerate a jolt that is already strong")

    # The live level control must leave the balance alone.
    for clip in ("idle", "pull"):
        lost = [table[clip]["ears, room on"][f"{a}-{b}"]["share_db"] - table[clip]["output, room on"][f"{a}-{b}"]["share_db"] for a, b in bands]
        r.check(f"{clip}: bass lost in level control, dB", max(lost), max(lost) < 1.5, "< 1.5 in any band from 25 Hz")
        r.check(f"{clip}: bass added by level control, dB", -min(lost), -min(lost) < 2.5, "< 2.5: riding lifts the quiet start of a pull, where the lowest notes are")
    for name in ("idle", "hold", "blip", "pull"):
        x = r.load(f"live_on_{name}")
        peak = np.abs(x).max()
        r.check(f"{name}: peak", peak, peak < 0.971, "< 0.971: never clips")
        mono = 10 * np.log10(np.mean(x.mean(axis=1) ** 2) / np.mean(x**2))
        r.check(f"{name}: mono sum, dB", mono, mono > -2.8, "> -2.8: unrelated channels lose 3, opposite ones vanish")
    quiet, loud = (rms(r.load(f"live_on_{n}")[RATE // 2 :]) for n in ("idle", "hold"))
    top = r.load("live_on_pull")
    lift = int(r.facts["lift_pull"] * RATE)
    idles = [db(rms(r.load(f"live_on_idle_{draw}")[RATE // 2 :])) for draw in range(1, 7)]
    span = db(rms(top[lift - RATE : lift])) - float(np.mean(idles))
    r.check("full load over idle, mean of 6 idles, dB", span, 14 <= span <= 28, "14 .. 28: the tape recorder kept about 13, the car makes about 35")
    r.save(fig, "05_bass")
    r.tables["levels_dbfs"] = {"idle": round(db(quiet), 1), "idles": [round(x, 1) for x in idles], "hold": round(db(loud), 1), "pull": round(db(rms(top[lift - RATE : lift])), 1)}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--probes", type=Path, help="reuse this folder instead of rendering")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    probes = a.probes
    if probes is None:
        probes = a.out / "probes"
        subprocess.run(["cargo", "run", "--release", "-q", "-p", "svj-audio", "--bin", "svj-space", "--", str(probes.resolve())], cwd=ROOT, check=True)
    r = Report(probes, a.out)
    with ThreadPoolExecutor(4) as pool:
        for done in [pool.submit(part, r) for part in (head, hall, body, motion, bass)]:
            done.result()
    r.checks.sort(key=lambda c: c["ok"])
    ok = all(c["ok"] for c in r.checks)
    (a.out / "report.json").write_text(json.dumps({"pass": ok, "checks": r.checks, "tables": r.tables, "facts": r.facts}, indent=1), encoding="utf-8")
    for c in r.checks:
        print(f"{'ok  ' if c['ok'] else 'FAIL'} {c['check']:52} {c['value']:>9}   want {c['want']}")
    print(json.dumps(r.tables, indent=None))
    print("PASS" if ok else "FAIL")
    sys.exit(not ok)


if __name__ == "__main__":
    main()
