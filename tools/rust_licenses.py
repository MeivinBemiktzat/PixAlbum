"""Collects the licences of the Rust libraries used outside Windows. usage: rust_licenses.py > app/assets/licenses/rust-libraries.txt"""
import json, subprocess, glob, os
m = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"])); used = set()
for t in ["x86_64-unknown-linux-gnu", "aarch64-apple-darwin", "aarch64-linux-android"]:
    for l in subprocess.check_output(["cargo", "tree", "-e", "normal", "--prefix", "none", "--target", t, "-f", "{p}"], text=True).splitlines(): used.add(tuple(l.split()[:2]))
texts, done = {}, []
for p in sorted(m["packages"], key=lambda p: p["name"]):
    if (p["name"], "v" + p["version"]) not in used or not p["source"]: continue
    done.append(f'{p["name"]} {p["version"]}: {p["license"]}'); d = os.path.dirname(p["manifest_path"]); f = [x for x in sorted(glob.glob(d + "/*")) if os.path.basename(x).upper().startswith(("LICEN", "COPYING", "NOTICE"))and os.path.isfile(x)]
    mit = [x for x in f if "MIT" in x.upper()]; f = mit[:1] if mit else f
    for x in f: texts.setdefault(open(x, encoding="utf8", errors="replace").read().strip(), []).append(p["name"])
print("Rust libraries in the macOS, Linux and Android versions\n\n" + "\n".join(done))
for t, n in texts.items(): print("\n" + "=" * 80 + "\n" + ", ".join(n) + "\n\n" + t)
