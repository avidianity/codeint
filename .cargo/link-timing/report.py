from pathlib import Path
import sys

rows = []
for line in Path(sys.argv[1]).read_text().splitlines():
    start, end, name = line.split("\t")
    rows.append((int(start), int(end), name))
if not rows:
    raise SystemExit("No clang link commands recorded")
covered = 0
last = 0
for start, end, _ in sorted(rows):
    covered += max(0, end - max(last, start))
    last = max(last, end)
print(f"Link commands: {len(rows)}; wall time with at least one active link: {covered / 1e9:.3f}s")
for start, end, name in sorted(rows, key=lambda row: row[1] - row[0], reverse=True):
    print(f"link {(end - start) / 1e9:.3f}s {name}")
