"""Turns a mod's src/ folder into the single module file the mixin tool takes:
src/api/, then every src/abilities/<name>.rs with its <name>.wgsl, then
src/core.rs. Files starting with _ are left out. See ABILITIES.md."""
from pathlib import Path


def wgsl(name, path):
    text = path.read_text()
    if '"####' in text:
        raise ValueError(f'{path.name} may not contain "####')
    return f'pub const {name}: &str = r####"{text}"####;\n'


def assemble(mod):
    src = mod / "src"
    if not src.is_dir():
        return
    abilities = sorted(p for p in (src / "abilities").glob("*.rs") if not p.name.startswith("_"))
    out = ["// Made from src/ by assemble.py: edit that instead.\n",
           "pub(super) mod api {\n", (src / "api" / "mod.rs").read_text(),
           "pub mod world {\n", (src / "api" / "world.rs").read_text(), "}\n",
           wgsl("PRELUDE", src / "api" / "prelude.wgsl"), wgsl("MENU", src / "api" / "menu.wgsl"), "}\n",
           "mod abilities {\n"]
    for rs in abilities:
        out += [f"pub mod {rs.stem} {{\n", rs.read_text(), wgsl("WGSL", rs.with_suffix(".wgsl")), "}\n"]
    out.append("pub fn all() -> Vec<(&'static str, &'static dyn super::api::Ability, &'static str)> {\n    vec![\n")
    out += [f'        ("{p.stem}", &{p.stem}::Def, {p.stem}::WGSL),\n' for p in abilities]
    out += ["    ]\n}\n}\n", (src / "core.rs").read_text()]
    (mod / "runtime.rs").write_text("".join(out))


if __name__ == "__main__":
    import sys
    assemble(Path(sys.argv[1]))
