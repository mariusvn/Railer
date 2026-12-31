"""Self-check of content_packs.py, in temporary folders: python tools/test_content_packs.py"""

import json
import os
import shutil
import stat
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

import content_packs


class ContentPacksTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.project = Path(temporary.name)
        self.archives = self.project / "build/packs"
        self.model = self.write("content-packs/vehicles/wagon/model.glb", "model")
        self.write("content-packs/vehicles/Zebra.txt", "zebra")
        self.write("content-packs/routes/short/terrain/tile.terrain", "ground")
        self.write("content-packs/cache/download.data", "cache")
        self.write("content/routes/short/route.ron", "()")
        self.pack()

    def write(self, name, text):
        path = self.project / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def pack(self):
        content_packs.pack(self.project)
        return content_packs.read_manifest(self.project)

    def install(self, **options):
        return content_packs.install(self.project, self.archives, **options)

    def test_same_content_gives_the_same_archive(self):
        first = content_packs.read_manifest(self.project)
        self.assertEqual({"vehicles", "routes/short"}, first.keys())
        os.utime(self.model, (1_000_000_000, 1_000_000_000))
        self.assertEqual(first, self.pack())
        self.model.write_text("new model")
        second = self.pack()["vehicles"]
        self.assertEqual((2, ["changed wagon/model.glb"]), (second["version"], second["changes"]))

    def test_too_large_archive_is_refused(self):
        self.model.write_text("new model")
        before = content_packs.read_manifest(self.project)
        with mock.patch.object(content_packs, "MAXIMUM_ARCHIVE_SIZE", 10):
            self.assertRaises(content_packs.PackError, self.pack)
        self.assertEqual(before, content_packs.read_manifest(self.project))

    def test_missing_packs_are_installed(self):
        shutil.rmtree(self.project / "content-packs")
        self.assertFalse(content_packs.check(self.project))
        self.assertTrue(self.install())
        self.assertTrue(content_packs.check(self.project))
        self.assertEqual("model", self.model.read_text())

    def test_wrong_hash_is_refused(self):
        shutil.rmtree(self.project / "content-packs/vehicles")
        with (self.archives / "railer-vehicles-v1.zip").open("ab") as archive:
            archive.write(b"x")
        self.assertFalse(self.install())
        self.assertFalse((self.project / "content-packs/vehicles").exists())

    def test_unsafe_members_are_refused_even_with_the_right_hash(self):
        link = zipfile.ZipInfo("link")
        link.create_system = 3
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        shutil.rmtree(self.project / "content-packs/vehicles")
        manifest = content_packs.read_manifest(self.project)
        archive_path = self.archives / manifest["vehicles"]["file"]
        for member in ["../evil", "a/../../evil", ".. /evil", "/evil", "C:/evil", "C:evil", "..\\evil", link]:
            with self.subTest(member=member):
                with zipfile.ZipFile(archive_path, "w") as archive:
                    archive.writestr("good", "good")
                    if isinstance(member, str) and "\\" in member:
                        raw_member = zipfile.ZipInfo("placeholder")
                        raw_member.filename = member
                        member = raw_member
                    archive.writestr(member, "evil")
                manifest["vehicles"]["sha256"] = content_packs.hash_file(archive_path)
                self.write(content_packs.MANIFEST, json.dumps(manifest))
                with zipfile.ZipFile(archive_path) as archive:
                    with self.assertRaises(content_packs.PackError):
                        content_packs.ensure_safe_member(archive.infolist()[1])
                self.assertFalse(self.install())
                self.assertFalse((self.project / "content-packs/vehicles").exists())
                self.assertEqual([], [path for path in self.project.rglob("*") if "evil" in path.name])

    def test_modified_pack_is_kept(self):
        self.model.write_text("my work")
        self.assertFalse(self.install())
        self.assertEqual("my work", self.model.read_text())
        self.assertTrue(self.install(may_replace=True))
        self.assertEqual("model", self.model.read_text())
        kept_models = list((self.project / "content-packs/replaced").glob("vehicles-*/wagon/model.glb"))
        self.assertEqual(["my work"], [path.read_text() for path in kept_models])

    def test_failed_swap_restores_the_modified_pack(self):
        self.model.write_text("my work")
        rename = Path.rename

        def fail_for_new_files(path, target):
            if path.name.startswith(".installing-"):
                raise PermissionError("in use")
            return rename(path, target)

        with mock.patch.object(Path, "rename", fail_for_new_files):
            self.assertFalse(self.install(may_replace=True))
        self.assertEqual("my work", self.model.read_text())

    def test_game_folder(self):
        self.write("LICENSE.md", "licence")
        self.assertRaises(content_packs.PackError, content_packs.assemble_game, self.project)
        self.write("target/release/railer.exe", "game")
        self.write("content/routes/short/route.ron", """(name: "Short", sources: [
            (name: "Map (2018)", address: "https://example.org", licence: "ODbL", attribution: "Some \\"authors\\""),
        ])""")
        self.write("content/routes/test_yard/route.ron", "()")
        self.write("content-packs/routes/test_route/terrain/tile.terrain", "ground")
        content_packs.assemble_game(self.project)
        game = self.project / "build/railer"
        for name in ["railer.exe", "LICENSE.md", "content/packs.json", "content-packs/vehicles/wagon/model.glb"]:
            self.assertTrue((game / name).is_file(), name)
        self.assertFalse((game / "content-packs/cache").exists())
        self.assertTrue((game / "content/routes/short/route.ron").is_file())
        self.assertFalse((game / "content/routes/test_yard").exists())
        self.assertFalse((game / "content-packs/routes/test_route").exists())
        attributions = (game / "ATTRIBUTIONS.md").read_text(encoding="utf-8")
        self.assertIn('- Map (2018): Some "authors". ODbL. <https://example.org>', attributions)
        self.assertIn("licence of vehicles", attributions)
        self.assertRaises(content_packs.PackError, content_packs.assemble_game, self.project)


if __name__ == "__main__":
    unittest.main(buffer=True)
