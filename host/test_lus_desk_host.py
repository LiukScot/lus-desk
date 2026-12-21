"""The parts of the host reader that read text, on answers copied from real systems."""

import importlib.util
import pathlib
import unittest

spec = importlib.util.spec_from_file_location(
    "reader", pathlib.Path(__file__).with_name("lus-desk-host.py")
)
reader = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reader)


class Arrays(unittest.TestCase):
    def test_counts_a_degraded_array(self):
        mdstat = """Personalities : [raid1]
md0 : active raid1 sdb1[1] sda1[0]
      1953382464 blocks super 1.2 [2/2] [UU]
      bitmap: 0/15 pages [0KB], 65536KB chunk

md1 : active raid1 sdd1[1]
      976630464 blocks super 1.2 [2/1] [_U]

unused devices: <none>
"""
        self.assertEqual(reader.arrays(mdstat), {"arrays": 2, "degraded": 1})

    def test_counts_nothing_without_arrays(self):
        mdstat = "Personalities : \nunused devices: <none>\n"
        self.assertEqual(reader.arrays(mdstat), {"arrays": 0, "degraded": 0})


class Upgradable(unittest.TestCase):
    def test_counts_the_packages_apt_lists(self):
        listed = """Listing...
bash/stable 5.2.15-2+b8 amd64 [upgradable from: 5.2.15-2+b7]
libc6/stable-security 2.36-9+deb12u10 amd64 [upgradable from: 2.36-9+deb12u9]
"""
        self.assertEqual(reader.upgradable(listed), 2)
        self.assertEqual(reader.upgradable("Listing...\n"), 0)


if __name__ == "__main__":
    unittest.main()
