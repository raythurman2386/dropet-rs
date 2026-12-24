#!/usr/bin/env python3
"""Benchmark the Rust native window against the predecessor Blood window on X11.

Usage (from repo root, after `cargo build --release`):
    python3 tools/benchmarks/window.py \
        --blood ../dropet/dropet-window --rust target/release/dropet-window

Runs each window in `--demo --fps 20` mode on X11/XWayland, samples child CPU and RSS from
/proc after warmup, and prints median CPU % of one core and RSS. Standard library only.
"""
import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def proc_cpu_seconds(pid):
    try:
        data = open(f'/proc/{pid}/stat').read()
        rest = data[data.rfind(')') + 2:].split()
        return (int(rest[11]) + int(rest[12])) / os.sysconf('SC_CLK_TCK')
    except Exception:
        return None


def proc_rss_kb(pid):
    try:
        for line in open(f'/proc/{pid}/status'):
            if line.startswith('VmRSS:'):
                return int(line.split()[1])
    except Exception:
        pass
    return 0


def run_one(prefix, binary, cpu, seconds, warmup):
    env = dict(os.environ)
    env.pop('WAYLAND_DISPLAY', None)
    env.pop('DROPET_WINDOW_TEST_FRAMES', None)
    env.setdefault('DISPLAY', ':0')
    if not env.get('DISPLAY'):
        raise RuntimeError('window benchmark needs an X11 DISPLAY')
    log = open(os.path.join('/tmp', f'dropet-win-bench-{os.getpid()}.log'), 'wb')
    proc = subprocess.Popen(
        [*prefix, binary, '--demo', '--awake', '--fps', '20'],
        stdout=log, stderr=log, env=env, cwd='/tmp')
    try:
        time.sleep(warmup)
        if proc.poll() is not None:
            raise RuntimeError(f'window exited early rc={proc.returncode}')
        cpu0 = proc_cpu_seconds(proc.pid)
        t0 = time.monotonic()
        rss = []
        while time.monotonic() - t0 < seconds:
            c = proc_cpu_seconds(proc.pid)
            if c is None:
                break
            rss.append(proc_rss_kb(proc.pid))
            time.sleep(0.1)
        cpu1 = proc_cpu_seconds(proc.pid)
        elapsed = time.monotonic() - t0
        if cpu0 is None or cpu1 is None:
            raise RuntimeError('could not read /proc CPU stats')
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
        log.close()
    rss = [x for x in rss if x > 0]
    return {
        'cpu_pct_one_core': round(100.0 * (cpu1 - cpu0) / elapsed, 2),
        'rss_median_kb': round(statistics.median(rss)) if rss else 0,
        'rss_max_kb': max(rss) if rss else 0,
        'elapsed_s': round(elapsed, 2),
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--blood', default=os.path.join(ROOT, '..', 'dropet', 'dropet-window'))
    ap.add_argument('--rust', default=os.path.join(ROOT, 'target', 'release', 'dropet-window'))
    ap.add_argument('--cpu', type=int, default=3)
    ap.add_argument('--seconds', type=float, default=4.0)
    ap.add_argument('--warmup', type=float, default=1.8)
    ap.add_argument('--reps', type=int, default=3)
    args = ap.parse_args()
    if not os.environ.get('DISPLAY'):
        sys.exit('window benchmark needs an X11/XWayland DISPLAY (DISPLAY is unset)')
    blood = os.path.abspath(args.blood)
    rust = os.path.abspath(args.rust)
    for p in (blood, rust):
        if not os.path.isfile(p) or not os.access(p, os.X_OK):
            sys.exit(f'window binary not found/executable: {p}')
    taskset = shutil.which('taskset')
    prefix = [taskset, '-c', str(args.cpu)] if taskset and args.cpu is not None else []
    results = {}
    for label, binary in (('blood', blood), ('rust', rust)):
        reps = [run_one(prefix, binary, args.cpu, args.seconds, args.warmup) for _ in range(args.reps)]
        for i, r in enumerate(reps):
            print(label, i, json.dumps(r), flush=True)
        results[label] = {
            'cpu_pct_median': round(statistics.median(r['cpu_pct_one_core'] for r in reps), 2),
            'rss_median_kb': round(statistics.median(r['rss_median_kb'] for r in reps)),
            'rss_max_kb': max(r['rss_max_kb'] for r in reps),
            'reps': reps,
        }
    print('RESULT_JSON ' + json.dumps(results))


if __name__ == '__main__':
    main()
