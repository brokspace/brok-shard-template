import json
import unittest
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = json.loads((ROOT / "shard.json").read_text(encoding="utf-8"))
# The shard is one file without a .py suffix, as brok installs it.
LOADER = SourceFileLoader("shard", str(ROOT / MANIFEST["entrypoint"]))
SHARD = module_from_spec(spec_from_loader("shard", LOADER))
LOADER.exec_module(SHARD)


class Hello(unittest.TestCase):
    def test_greets_by_name(self):
        self.assertEqual(SHARD.greet({"name": "Ada"}), {"message": "Hello, Ada!"})

    def test_greets_the_world_otherwise(self):
        for payload in [None, {}, {"name": " "}, {"name": 1}, "Ada"]:
            self.assertEqual(SHARD.greet(payload), {"message": "Hello, world!"}, payload)

    def test_manifest_matches_the_code(self):
        self.assertEqual(MANIFEST["version"], SHARD.VERSION)


if __name__ == "__main__":
    unittest.main()
