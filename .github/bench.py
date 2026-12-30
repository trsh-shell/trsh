"""Compare two builds of the benchmarks and print a markdown summary.

usage: bench.py BASE HEAD, two divan benchmark binaries. Exits 1 if a benchmark got slower
by more than LIMIT, in two measurements in a row.
"""

import re
import statistics
import subprocess
import sys

ROUNDS = 10
LIMIT = 0.10

UNITS = {"ns": 1e-3, "µs": 1.0, "ms": 1e3, "s": 1e6}
ROW = re.compile(r"^(?P<above>(?:│  |   )*)[├╰]─ (?P<cells>.*)$")
FASTEST = re.compile(r"^(?P<name>.*?) +[\d.]+ \S+$")


def run(binary):
    """The median time of each benchmark, in µs."""
    done = subprocess.run([binary, "--bench"], capture_output=True, encoding="utf-8")
    if done.returncode != 0:
        sys.exit(f"{binary} failed:\n{done.stdout}{done.stderr}")
    medians = parse(done.stdout)
    if not medians:
        sys.exit(f"no benchmarks in the output of {binary}:\n{done.stdout}")
    return medians


def parse(text):
    path = []
    medians = {}
    for line in text.splitlines():
        row = ROW.match(line)
        if not row or row["cells"].endswith("(ignored)"):
            continue
        # From the right, as a name can hold the separator.
        head, _slowest, median, _mean, _samples, _iters = row["cells"].rsplit("│", 5)
        del path[len(row["above"]) // 3 :]
        if not median.strip():
            path.append(head.strip())
            continue
        name = "::".join([*path, FASTEST.match(head.strip())["name"]])
        if name in medians:
            sys.exit(f"two benchmarks are named {name}")
        number, unit = median.split()
        medians[name] = float(number) * UNITS[unit]
    return medians


def measure(base_binary, head_binary):
    """The median over ROUNDS runs of each binary, which take turns going first."""
    base_runs, head_runs = [], []
    for n in range(ROUNDS):
        order = [(base_binary, base_runs), (head_binary, head_runs)]
        for binary, runs in order if n % 2 == 0 else reversed(order):
            runs.append(run(binary))
    return overall(base_runs), overall(head_runs)


def overall(runs):
    return {name: statistics.median(r[name] for r in runs) for name in runs[0]}


def difference(base, head, name):
    return head[name] / base[name] - 1


def changed(base, head):
    """The benchmarks that got slower and those that got faster, by more than LIMIT."""
    both = [name for name in head if name in base]
    slower = {name for name in both if difference(base, head, name) > LIMIT}
    faster = {name for name in both if difference(base, head, name) < -LIMIT}
    return slower, faster


def show(us):
    return f"{us / 1e3:.2f} ms" if us >= 1e3 else f"{us:.1f} µs"


def print_table(base, head, names, slower):
    print("| benchmark | base | this change | difference |")
    print("|---|--:|--:|--:|")
    for name in names:
        if name not in head:
            print(f"| `{name}` | {show(base[name])} | | removed |")
        elif name not in base:
            print(f"| `{name}` | | {show(head[name])} | new |")
        else:
            mark = " ❌" if name in slower else ""
            change = f"{difference(base, head, name):+.1%}{mark}"
            print(f"| `{name}` | {show(base[name])} | {show(head[name])} | {change} |")


def print_summary(base, head, slower, faster):
    names = [*head, *(name for name in base if name not in head)]
    if slower or faster:
        print(f"**Benchmarks:** {len(slower)} slower, {len(faster)} faster by more than {LIMIT:.0%}\n")
        print_table(base, head, [n for n in names if n in slower or n in faster], slower)
    else:
        print(f"**Benchmarks:** none changed by more than {LIMIT:.0%}")
    print(f"\n<details><summary>All {len(names)} benchmarks</summary>\n")
    print_table(base, head, names, slower)
    print(f"\nMedians of {ROUNDS} alternating runs. A change over {LIMIT:.0%} is measured twice.")
    print("\n</details>")


def main():
    base_binary, head_binary = sys.argv[1:]
    base, head = measure(base_binary, head_binary)
    slower, faster = changed(base, head)
    if slower or faster:
        base, head = measure(base_binary, head_binary)
        slower_again, faster_again = changed(base, head)
        slower &= slower_again
        faster &= faster_again
    print_summary(base, head, slower, faster)
    if slower:
        sys.exit(1)


if __name__ == "__main__":
    main()
