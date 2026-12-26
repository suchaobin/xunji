"""Assemble a single offline HTML. Only packaging needs Python, the app runs Rust/Wasm."""
import argparse
import base64
import hashlib
import os
from pathlib import Path
import subprocess

here = Path(__file__).resolve().parent
root = here.parent
parser = argparse.ArgumentParser()
parser.add_argument("out", nargs="?", default="xunji.html")
parser.add_argument("--wasm", type=Path, help="pre-built xunji.wasm")
args = parser.parse_args()
wasm = args.wasm
if wasm is None:
    subprocess.run(["cargo", "build", "--offline", "--locked", "--release", "--target",
                    "wasm32-unknown-unknown", "--lib", "-j", "1"], cwd=root, check=True)
    wasm = root / os.environ.get("CARGO_TARGET_DIR", "target") / "wasm32-unknown-unknown/release/xunji.wasm"
module = wasm.read_bytes()
assert module.startswith(b"\x00asm")
script = (here / "client.js").read_text("utf8").replace("__WASM__",base64.b64encode(module).decode("ascii"))
script = script.replace("/*__PICKER__*/",(here / "picker.js").read_text("utf8"))
assert "</script" not in script.lower()
digest = base64.b64encode(hashlib.sha256(script.encode("utf8")).digest()).decode("ascii")
page = (here / "index.html").read_text("utf8").replace("__HASH__",digest).replace("__SCRIPT__",script)
out = Path(args.out).resolve()
out.write_bytes(page.encode("utf8"))
print(out, out.stat().st_size)
