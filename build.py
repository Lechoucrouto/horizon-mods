#!/usr/bin/env python3
"""Builds a copy of Horizon for each folder in mods/ into site/<folder>/, and
site/catalog.json for the game's mods browser. A mod that fails is left out."""
import hashlib, json, os, re, shutil, subprocess, sys
from pathlib import Path

root = Path(__file__).resolve().parent
horizon = Path(os.environ.get("HORIZON", root / "horizon")).resolve()
mixins = os.environ.get("MIXINS", "horizon-mixins")
site, work = root / "site", root / "work"
# The main site, as seen from site/<mod>/.
ASSETS = "../../horizon-web-pages/"

shutil.rmtree(site, ignore_errors=True)
site.mkdir()
catalog = []
for mod in sorted(p for p in (root / "mods").iterdir() if p.is_dir()):
    try:
        if not re.fullmatch(r"[a-z0-9-]+", mod.name):
            raise ValueError("folder names are lower-case letters, digits and hyphens")
        info = json.loads((mod / "mod.json").read_text())
        only, stage, dist = work / "only", work / "stage", site / mod.name
        shutil.rmtree(only, ignore_errors=True)
        shutil.copytree(mod, only / mod.name)
        subprocess.run([mixins, "apply", "--workspace", str(horizon), "--mods", str(only),
                        "--out", str(stage)], check=True)
        env = dict(os.environ, BUNDLE="0", DIST=str(dist), CARGO_TARGET_DIR=str(work / "target"))
        subprocess.run(["bash", str(stage / "web" / "build.sh")], env=env, check=True)
        page = dist / "index.html"
        meta = (f'<meta name="horizon-assets" content="{ASSETS}">\n'
                f'<meta name="horizon-mod" content="{mod.name}">\n<style>')
        page.write_text(page.read_text().replace("<style>", meta, 1))
        files = ("pkg/horizon-client_bg.wasm", "pkg/horizon-client.js", "main.js", "worker.js")
        hashes = {f: hashlib.sha256((dist / f).read_bytes()).hexdigest()[:16] for f in files}
        (dist / "build.json").write_text(json.dumps(hashes))
        catalog.append({"id": mod.name, "name": info["name"], "description": info.get("description", "")})
    except Exception as error:
        print(f"::warning::mod {mod.name} left out: {error}", file=sys.stderr)
        shutil.rmtree(site / mod.name, ignore_errors=True)
(site / "catalog.json").write_text(json.dumps(catalog, indent=1))
(site / ".nojekyll").touch()
print(f"built {len(catalog)} mod(s)")
