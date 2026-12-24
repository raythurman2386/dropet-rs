#!/usr/bin/env python3
"""Benchmark the Rust dropet CLI/terminal against the predecessor Blood build.

Usage (from repo root, after `cargo build --release`):
    python3 tools/benchmarks/cli_terminal.py \
        --blood ../dropet/dropet --rust target/release/dropet

Only the Python standard library is required. Results are printed as human-readable lines
and as a JSON object prefixed with RESULT_JSON. Measured values in docs/BENCHMARKS.md were
produced with this script on Linux (taskset-pinned process affinity where available).
"""
import argparse
import errno
import fcntl
import json
import os
import pty
import re
import select
import shutil
import signal
import statistics
import struct
import subprocess
import sys
import termios
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def prefix_for(cpu):
    taskset = shutil.which('taskset')
    if cpu is not None and taskset:
        return [taskset, '-c', str(cpu)]
    return []


def bench_cli(prefix, binary, args, runs, warmup=3):
    cmd = [*prefix, binary, *args]
    for _ in range(warmup):
        subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    times = []
    for _ in range(runs):
        t = time.perf_counter_ns()
        subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        times.append((time.perf_counter_ns() - t) / 1e6)
    times.sort()
    return {
        'median_ms': round(statistics.median(times), 3),
        'mean_ms': round(statistics.mean(times), 3),
        'min_ms': round(times[0], 3),
        'p95_ms': round(times[int(0.95 * (len(times) - 1))], 3),
        'runs': runs,
    }


def proc_cpu_seconds(pid):
    try:
        data = open(f'/proc/{pid}/stat').read()
        rest = data[data.rfind(')') + 2:].split()
        ticks = os.sysconf('SC_CLK_TCK')
        return (int(rest[11]) + int(rest[12])) / ticks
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


def set_winsize(fd, cols, rows, xpix, ypix):
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', rows, cols, xpix, ypix))


def run_terminal(prefix, binary, mode, seconds=4.8):
    """Run a demo loop under a real PTY and measure child CPU, RSS, output bytes."""
    cols, rows, xpix, ypix = (100, 36, 0, 0) if mode == 'halfblock' else (120, 40, 1200, 800)
    master, slave = pty.openpty()
    set_winsize(slave, cols, rows, xpix, ypix)
    env = dict(os.environ)
    env.setdefault('TERM', 'xterm-256color')
    argv = [*prefix, binary, '--mode', mode, '--demo', '--fps', '20', '--awake', '--mute']
    t0 = time.monotonic()
    proc = subprocess.Popen(argv, stdin=slave, stdout=slave, stderr=slave, env=env,
                            close_fds=True, preexec_fn=os.setsid, cwd='/tmp')
    os.close(slave)
    out = bytearray()
    cpu_last = None
    rss_max = 0
    try:
        while time.monotonic() - t0 < seconds:
            r, _, _ = select.select([master], [], [], 0.02)
            if r:
                try:
                    data = os.read(master, 65536)
                    if data:
                        out.extend(data)
                except OSError as e:
                    if e.errno not in (errno.EAGAIN, errno.EIO):
                        raise
            c = proc_cpu_seconds(proc.pid)
            if c is not None:
                cpu_last = c
            rss_max = max(rss_max, proc_rss_kb(proc.pid))
        try:
            os.write(master, b'q')
        except OSError:
            pass
        try:
            proc.wait(timeout=2.0)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    finally:
        try:
            os.close(master)
        except OSError:
            pass
    elapsed = time.monotonic() - t0
    raw = bytes(out)
    frames = len(re.findall(rb'\x1b_Ga=T', raw)) if mode == 'kitty' else len(re.findall(rb'\x1b\[1;1H', raw))
    return {
        'cpu_pct_one_core': round(100.0 * (cpu_last or 0.0) / elapsed, 2),
        'peak_rss_kb': rss_max,
        'bytes_out': len(raw),
        'frames': frames,
        'elapsed_s': round(elapsed, 2),
        'exit_code': proc.returncode,
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--blood', default=os.path.join(ROOT, '..', 'dropet', 'dropet'))
    ap.add_argument('--rust', default=os.path.join(ROOT, 'target', 'release', 'dropet'))
    ap.add_argument('--cpu', type=int, default=2, help='CPU affinity to pin subprocesses to (none to disable)')
    ap.add_argument('--terminal-reps', type=int, default=2)
    ap.add_argument('--selftest', action='store_true', help='smaller run to sanity-check the harness')
    args = ap.parse_args()
    blood = os.path.abspath(args.blood)
    rust = os.path.abspath(args.rust)
    for p in (blood, rust):
        if not os.path.isfile(p) or not os.access(p, os.X_OK):
            sys.exit(f'benchmark binary not found/executable: {p}')
    prefix = prefix_for(args.cpu)
    tmp = os.path.join('/tmp', f'dropet-bench-{os.getpid()}')
    os.makedirs(tmp, exist_ok=True)
    save = os.path.join(tmp, 'pet.save')
    subprocess.run([rust, '--reset', '--save', save, '--blood', 'Bombay'],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)

    shot_runs = 6 if args.selftest else 30
    cli_tasks = {
        'version': (['--version'], 20 if args.selftest else 100),
        'status': (['--status', '--awake', '--save', save], 16 if args.selftest else 80),
        'shot_demo_t28.5_scale4': (
            ['--demo', '--at', '28.5', '--scale', '4', '--shot', os.path.join(tmp, 'a.png')],
            shot_runs,
        ),
        'shot_demo_rhnull_hatch_scale4': (
            ['--demo', '--at', '2.9', '--blood', 'Rh-null', '--scale', '4', '--shot', os.path.join(tmp, 'b.png')],
            shot_runs,
        ),
        'shot_demo_t13.9_scale6': (
            ['--demo', '--at', '13.9', '--scale', '6', '--shot', os.path.join(tmp, 'c.png')],
            shot_runs,
        ),
    }
    results = {'cli': {}, 'terminal': {}}
    for name, (cli_args, runs) in cli_tasks.items():
        b = bench_cli(prefix, blood, cli_args, runs, warmup=2 if args.selftest else 3)
        r = bench_cli(prefix, rust, cli_args, runs, warmup=2 if args.selftest else 3)
        results['cli'][name] = {
            'blood': b,
            'rust': r,
            'speedup_rust_vs_blood': round(b['median_ms'] / r['median_ms'], 2),
        }
        print('CLI', name, json.dumps(results['cli'][name]), flush=True)

    # Scale sweep: separates fixed startup from PNG encode cost.
    results['shot_scale_sweep'] = {}
    for scale in ([1, 4] if args.selftest else [1, 2, 4, 6]):
        cli_args = ['--demo', '--at', '28.5', '--scale', str(scale), '--shot', os.path.join(tmp, 's.png')]
        b = bench_cli(prefix, blood, cli_args, shot_runs)
        r = bench_cli(prefix, rust, cli_args, shot_runs)
        results['shot_scale_sweep'][str(scale)] = {
            'blood_ms': b['median_ms'], 'rust_ms': r['median_ms'],
            'ratio': round(r['median_ms'] / b['median_ms'], 2),
        }
        print('SHOT_SCALE', scale, json.dumps(results['shot_scale_sweep'][str(scale)]), flush=True)

    term_seconds = 1.5 if args.selftest else 4.8
    reps = 1 if args.selftest else args.terminal_reps
    for mode in ('halfblock', 'kitty'):
        for label, binary in (('blood', blood), ('rust', rust)):
            rs = [run_terminal(prefix, binary, mode, term_seconds) for _ in range(reps)]
            summary = {
                'cpu_pct': round(statistics.median(x['cpu_pct_one_core'] for x in rs), 2),
                'peak_rss_kb': max(x['peak_rss_kb'] for x in rs),
                'bytes_out': round(statistics.median(x['bytes_out'] for x in rs)),
                'frames': round(statistics.median(x['frames'] for x in rs)),
                'elapsed_s': round(statistics.median(x['elapsed_s'] for x in rs), 2),
            }
            results['terminal'].setdefault(mode, {})[label] = summary
            print('TERMINAL', mode, label, json.dumps(summary), flush=True)

    shutil.rmtree(tmp, ignore_errors=True)
    print('RESULT_JSON ' + json.dumps(results))


if __name__ == '__main__':
    main()
