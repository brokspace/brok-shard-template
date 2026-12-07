#!/usr/bin/env python3
"""The checker of the language variants: installs each one into a temporary
workspace with a real brok and checks that it answers the hello.

    python3 variants/check.py path/to/brok [python typescript java]

`brok shard install` validates `shard.json` and builds the shard. Linux and macOS.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

VARIANTS = Path(__file__).resolve().parent


def main():
    brok = str(Path(sys.argv[1]).resolve())
    languages = sys.argv[2:] or ["python", "typescript", "java"]
    with tempfile.TemporaryDirectory(prefix="brok-variants-") as temp:
        temp = Path(temp)
        workspace = temp / "workspace"
        workspace.mkdir()
        # Nothing of the user's brok is read or written.
        env = dict(os.environ, BROK_CONFIG_DIR=str(temp / "config"), BROK_MODELS_DIR=str(temp / "models"),
                   BROKSPACE_HOME=str(temp / "home"))

        def run(*args):
            done = subprocess.run([brok, *args], cwd=workspace, env=env, capture_output=True, text=True, timeout=300)
            if done.returncode:
                sys.exit(f"brok {' '.join(args)} failed:\n{done.stdout}{done.stderr}")

        # A workspace may declare either kind of JavaScript; a shard must not care.
        (workspace / "package.json").write_text('{"type": "module"}\n')
        run("init", "--yes", "--no-agent", "--skip-model", "--no-llm", "--no-integrations")
        for language in languages:
            copy = temp / language
            shutil.copytree(VARIANTS / language, copy, ignore=shutil.ignore_patterns("out", "dist", "__pycache__"))
            run("shard", "install", str(copy), "--yes")
        names = [f"hello-{language}" for language in languages]
        tail_file = temp / "tail.txt"
        run("start")
        tail = None
        try:
            workspace_id = (workspace / ".brokspace" / "id").read_text().strip()
            logs = temp / "home" / "workspaces" / workspace_id / "logs"
            wait(lambda: all("ready" in read(logs / f"{n}.log") for n in names), "the shards to be ready", logs)
            with open(tail_file, "w") as out:
                tail = subprocess.Popen([brok, "bus", "tail", "*"], cwd=workspace, env=env, stdout=out)
            for name in names:
                marker = f" {name}:greeting from {name} "

                def greeted():
                    run("bus", "emit", f"{name}:hello", json.dumps({"name": "Zoë"}))
                    time.sleep(0.5)  # `tail` may still be connecting
                    return marker in read(tail_file)

                wait(greeted, f"{name} to greet", logs)
                line = next(line for line in read(tail_file).splitlines() if marker in line)
                greeting = json.loads(line.split(marker, 1)[1])
                assert greeting == {"message": "Hello, Zoë!"}, (name, greeting)
                print(f"ok {name}")
        finally:
            if tail:
                tail.kill()
            run("stop")
        for name in names:
            log = read(logs / f"{name}.log")
            assert "bus error" not in log, log
    print("all variants work")


def read(path):
    return path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""


def wait(condition, what, logs):
    deadline = time.time() + 60
    while not condition():
        if time.time() > deadline:
            shown = "\n".join(f"--- {p.name}\n{read(p)[-2000:]}" for p in logs.glob("*.log"))
            sys.exit(f"timed out waiting for {what}\n{shown}")
        time.sleep(0.2)


if __name__ == "__main__":
    main()
