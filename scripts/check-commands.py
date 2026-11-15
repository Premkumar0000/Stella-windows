#!/usr/bin/env python3
"""Cross-checks every frontend `call('command', {...})` against the Rust Tauri commands:
command exists, is registered in lib.rs, listed in build.rs, granted in the capability, and that
argument names match (camelCase in JS ↔ snake_case in Rust; required args present, no unknown args)."""
import json, pathlib, re, sys

root = pathlib.Path(__file__).resolve().parent.parent
rust_files = list((root / "src-tauri/src").glob("*.rs"))
skip_types = ("State<", "AppHandle", "WebviewWindow", "Window")

def camel(s):
    p = s.split("_")
    return p[0] + "".join(x.title() for x in p[1:])

commands = {}
for f in rust_files:
    src = f.read_text(encoding="utf-8")
    for m in re.finditer(r"#\[tauri::command\]\s*pub async fn (\w+)(?:<[^>]*>)?\((.*?)\)\s*->", src, re.S):
        name, params = m.group(1), m.group(2)
        args = {}
        depth = 0; cur = ""
        for ch in params:
            if ch in "<([": depth += 1
            if ch in ">)]": depth -= 1
            if ch == "," and depth == 0:
                args_raw = cur; cur = ""
                if args_raw.strip(): 
                    n, t = args_raw.split(":", 1); args[n.strip()] = t.strip()
                continue
            cur += ch
        if cur.strip():
            n, t = cur.split(":", 1); args[n.strip()] = t.strip()
        real = {camel(k): (t.startswith("Option<")) for k, t in args.items() if not any(s in t for s in skip_types)}
        commands[name] = (real, f.name)

lib = (root / "src-tauri/src/lib.rs").read_text(encoding="utf-8")
registered = set(re.findall(r"(?:commands|modules|extras)::(\w+),", lib))
build = set(re.findall(r'"(\w+)",', (root / "src-tauri/build.rs").read_text(encoding="utf-8")))
cap = set(p.removeprefix("allow-").replace("-", "_") for p in json.loads((root / "src-tauri/capabilities/main.json").read_text(encoding="utf-8"))["permissions"])

problems = []
calls = 0
for f in [*(root / "src").rglob("*.ts"), *(root / "src").rglob("*.svelte")]:
    src = f.read_text(encoding="utf-8")
    for m in re.finditer(r"call<[^(]*>\(\s*'(\w+)'\s*(?:,\s*\{([^}]*)\})?\s*\)|call\(\s*'(\w+)'\s*(?:,\s*\{([^}]*)\})?\s*\)", src, re.S):
        name = m.group(1) or m.group(3)
        body = m.group(2) if m.group(1) else m.group(4)
        calls += 1
        keys = set()
        if body:
            for part in body.split(","):
                part = part.strip()
                if part:
                    keys.add(part.split(":")[0].strip())
        where = f"{f.relative_to(root)}"
        if name not in commands:
            problems.append(f"{where}: '{name}' has no Rust command"); continue
        args, rf = commands[name]
        for k in keys - set(args):
            problems.append(f"{where}: '{name}' passes unknown argument '{k}'")
        for k, optional in args.items():
            if not optional and k not in keys:
                problems.append(f"{where}: '{name}' is missing required argument '{k}'")
        for label, s in (("registered in lib.rs", registered), ("listed in build.rs", build), ("granted in capabilities", cap)):
            if name not in s:
                problems.append(f"{where}: '{name}' is not {label}")

used = set()
for f in [*(root / "src").rglob("*.ts"), *(root / "src").rglob("*.svelte")]:
    used |= set(re.findall(r"call(?:<[^(]*>)?\(\s*'(\w+)'", f.read_text(encoding="utf-8"), re.S))
unused = sorted(set(commands) - used)
print(f"Rust commands: {len(commands)} · frontend calls checked: {calls}")
print(f"Commands not called from the UI: {', '.join(unused) if unused else 'none'}")
extra_caps = sorted(cap - set(commands))
if extra_caps: problems.append(f"capability grants unknown commands: {extra_caps}")
if problems:
    print("PROBLEMS:"); [print("  - " + p) for p in problems]; sys.exit(1)
print("OK: every UI call matches a registered, permitted command with correct arguments.")
