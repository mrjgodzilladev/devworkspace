"""Measure direct Linux launches on an isolated X11 display, with fresh XDG data."""

import argparse
import json
import os
from pathlib import Path
import statistics
import subprocess
import time
from tempfile import TemporaryDirectory

from desktop_smoke import process_totals


def launch(executable, profile):
    env = os.environ | {
        "GDK_BACKEND": "x11",
        "XDG_CONFIG_HOME": str(profile / "config"),
        "XDG_CACHE_HOME": str(profile / "cache"),
        "XDG_DATA_HOME": str(profile / "data"),
    }
    started = time.perf_counter()
    child = subprocess.Popen([executable], env=env, stdout=subprocess.DEVNULL)
    try:
        while time.perf_counter() - started < 15:
            if child.poll() is not None:
                raise RuntimeError(f"Desktop exited with status {child.returncode}")
            window = subprocess.run(
                ["xdotool", "search", "--onlyvisible", "--pid", str(child.pid), "--name", "DevWorkspace"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            if window.returncode == 0:
                break
            time.sleep(0.02)
        else:
            raise RuntimeError("Desktop window did not become visible")
        visible_ms = (time.perf_counter() - started) * 1000
        time.sleep(3)
        rows = process_totals(executable)
        rust = next(row for row in rows if row[0] == child.pid)
        return {
            "visible_ms": round(visible_ms, 1),
            "rust_rss_kib": rust[3],
            "aggregate_pss_kib": sum(row[4] for row in rows),
            "processes": [
                {"name": name, "rss_kib": rss, "pss_kib": pss}
                for _, name, _, rss, pss in rows
            ],
        }
    finally:
        if child.poll() is None:
            child.terminate()
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", type=Path, nargs="+")
    parser.add_argument("--runs", type=int, default=3, choices=range(1, 11))
    options = parser.parse_args()
    if not os.environ.get("DISPLAY"):
        parser.error("An isolated X11 DISPLAY is required")
    observations = {str(binary.resolve()): [] for binary in options.binaries}
    with TemporaryDirectory(prefix="devworkspace-benchmark-") as temp:
        for run in range(options.runs):
            for index, (binary, samples) in enumerate(observations.items()):
                samples.append(launch(Path(binary), Path(temp) / f"{run}-{index}"))
    print(json.dumps({
        binary: {
            "samples": samples,
            "medians": {
                metric: statistics.median(sample[metric] for sample in samples)
                for metric in ("visible_ms", "rust_rss_kib", "aggregate_pss_kib")
            },
        }
        for binary, samples in observations.items()
    }, indent=2))


if __name__ == "__main__":
    main()
