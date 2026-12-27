"""Validates critic JSON and computes scores in code (docs/GAUNTLET.md §2-4).

  python tools/check_verdict.py --round gauntlet/round_01/pathtrace

Reads key.json and critic_<family>[_n].json (families: opus, neon) from the round folder and writes
result.json there. A camera's score is the mean of the two family means, rounded DOWN to an integer.
Exit codes: 0 valid, 1 invalid verdicts, 2 calibration void (scoring rounds only).
"""
import argparse
import hashlib
import json
import math
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SEVERITIES = {"critical", "major", "minor"}
LAYERS = {"geometry", "material", "light", "renderer"}
FAMILIES = ("opus", "neon")


def ceiling(defects: list[dict]) -> int:
    s = [d["severity"] for d in defects]
    if "critical" in s:
        return 5
    if "major" in s:
        return 6
    return 7 if s.count("minor") >= 3 else 10


def score_errors(v: dict, key: dict) -> list[str]:
    errors = []
    names = [i.get("image") for i in v.get("images", [])]
    if sorted(map(str, names)) != sorted(key["images"]):
        errors.append("does not cover every image exactly once")
    for item in v.get("images", []):
        name = item.get("image")
        # bool is an int in Python; 8.0 is a float and is rejected on purpose.
        if type(item.get("score")) is not int or not 1 <= item["score"] <= 10:
            errors.append(f"{name}: score {item.get('score')!r} is not an integer 1-10")
        if not isinstance(item.get("defects"), list):
            errors.append(f"{name}: no defect list")
            continue
        for d in item["defects"]:
            box = d.get("crop_bbox")
            ok_box = isinstance(box, list) and len(box) == 4 and all(isinstance(n, (int, float)) for n in box)
            if d.get("severity") not in SEVERITIES or d.get("layer") not in LAYERS or not ok_box:
                errors.append(f"{name}: malformed defect {d}")
            elif not d.get("description") or not d.get("ref_match"):
                errors.append(f"{name}: defect without description or ref_match")
    return errors


def pair_errors(v: dict, key: dict) -> list[str]:
    pairs = v.get("pairs", [])
    errors = [] if sorted(str(p.get("pair")) for p in pairs) == sorted(key["images"]) else ["does not cover every pair exactly once"]
    return errors + [f"{p.get('pair')}: winner {p.get('winner')!r}" for p in pairs if p.get("winner") not in ("A", "B", "tie")]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--round", type=Path, required=True)
    a = p.parse_args()
    key = json.loads((a.round / "key.json").read_text(encoding="utf-8"))
    pairwise = key["kind"] == "pairwise"
    files = sorted(a.round.glob("critic_*.json"))
    digest = lambda f: hashlib.md5(f.read_bytes()).hexdigest()
    seen: dict[str, Path] = {}
    for f in (ROOT / "gauntlet").rglob("critic_*.json"):
        if f.resolve() not in {x.resolve() for x in files}:
            seen[digest(f)] = f

    errors, verdicts = [], []
    family = lambda f: f.stem.split("_")[1]
    missing = set(FAMILIES) - {family(f) for f in files}
    unknown = {family(f) for f in files} - set(FAMILIES)
    if missing or unknown:
        errors.append(f"missing critics: {sorted(missing)}; unknown critics: {sorted(unknown)}")
    for f in files:
        md5 = digest(f)
        if md5 in seen:
            errors.append(f"{f.name}: identical to {seen[md5]}")
        seen[md5] = f
        try:
            v = json.loads(f.read_text(encoding="utf-8"))
        except json.JSONDecodeError as e:
            errors.append(f"{f.name}: {e}")
            continue
        if v.get("pack_id") != key["pack_id"]:
            errors.append(f"{f.name}: pack_id {v.get('pack_id')} belongs to another pack")
        errors += [f"{f.name}: {e}" for e in (pair_errors if pairwise else score_errors)(v, key)]
        verdicts.append(v)
    if errors:
        print("INVALID\n  " + "\n  ".join(errors))
        sys.exit(1)

    result: dict = {"kind": key["kind"], "mode": key["mode"], "commit": key["commit"], "capture_manifest_sha": key["capture_manifest_sha"]}
    if pairwise:
        rows = {}
        for name, meta in key["images"].items():
            votes = [next(p for p in v["pairs"] if p["pair"] == name) for v in verdicts]
            score = sum(0 if x["winner"] == "tie" else (1 if x["winner"] == meta["candidate"] else -1) for x in votes)
            rows[meta["camera"]] = {
                "result": "win" if score > 0 else "loss" if score < 0 else "tie", "margin": score,
                "reasons": [{"winner": "tie" if x["winner"] == "tie" else "candidate" if x["winner"] == meta["candidate"] else "base",
                             "reason": x.get("reason"), "worse": x.get("worse_defects")} for x in votes],
            }
        result["cameras"] = rows
        for cam, r in rows.items():
            print(f"{cam:18} {r['result']} ({r['margin']:+d})")
    else:
        rows, void = {}, []
        for name, meta in key["images"].items():
            items = [next(i for i in v["images"] if i["image"] == name) for v in verdicts]
            raw = [i["score"] for i in items]
            final = [min(i["score"], ceiling(i["defects"])) for i in items]
            by_family = {n: statistics.fmean(s for f, s in zip(files, final) if family(f) == n) for n in FAMILIES}
            mean = statistics.fmean(by_family.values())
            rows[meta["camera"]] = {
                "kind": meta["kind"], "critics": [f.stem for f in files], "raw": raw, "capped": final,
                "by_family": by_family, "mean": mean, "score": math.floor(mean),
                "disputed": abs(by_family["opus"] - by_family["neon"]) >= 2,
                "defects": [d | {"critic": k + 1} for k, i in enumerate(items) for d in i["defects"]],
            }
            # Each family must calibrate on its own: averaging would let one hide the other's bias.
            for n, s in by_family.items():
                if meta["kind"] == "holdout" and s < 9:
                    void.append(f"{n}: real photo {meta['camera']} scored {s:g}")
                if meta["kind"] == "control" and s > 6:
                    void.append(f"{n}: control image scored {s:g}")
        if not any(m["kind"] == "control" for m in key["images"].values()):
            void.append("no control image in the pack")
        renders = {c: r["score"] for c, r in rows.items() if r["kind"] == "render"}
        result |= {"images": rows, "min_score": min(renders.values()), "void": void}
        for cam, r in rows.items():
            print(f"{cam:22} {r['kind']:8} score {r['score']}  mean {r['mean']:.1f}  capped {r['capped']}  raw {r['raw']}{'  DISPUTED' if r['disputed'] else ''}")
        print(f"minimum over renders: {result['min_score']}")
        if void:
            print("VOID ROUND\n  " + "\n  ".join(void))
    (a.round / "result.json").write_text(json.dumps(result, indent=2, ensure_ascii=False), encoding="utf-8")
    sys.exit(2 if result.get("void") else 0)


if __name__ == "__main__":
    main()
