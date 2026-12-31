"""Ship the current version picker so it can migrate existing settings."""

from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from installer import ONLINE
from package import BUILD, ROOT, SETUP, zipped


def main():
    subprocess.run(["mise", "run", "windows:installer"], cwd=ROOT, check=True)
    folder = BUILD / "booth"
    folder.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=BUILD) as temp:
        archive = (Path(temp) / ONLINE).with_suffix(".zip")
        zipped(archive, {ONLINE: SETUP / ONLINE})
        archive.replace(folder / archive.name)
        print(f"Ready: {folder / archive.name}")


if __name__ == "__main__":
    main()
