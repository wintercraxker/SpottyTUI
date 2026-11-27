#!/usr/bin/env python3
"""Check bundled startup assets and local Markdown references."""
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
LINK = re.compile(r"(?:\]\(([^()\s]+)\)|(?:href|src)=\"([^\"]+)\")")
EMBED = re.compile(r'expression!\("([a-z0-9-]+)"\)')


def verify_links():
    for page in sorted([*ROOT.glob("*.md"), *(ROOT / "docs").glob("*.md"),
                        *(ROOT / "benchmarks").glob("*.md")]):
        content = re.sub(r"```.*?```", "", page.read_text(), flags=re.S)
        for markdown, html in LINK.findall(content):
            url = urlsplit(markdown or html)
            if url.scheme or url.netloc:
                continue
            target = page.parent / unquote(url.path) if url.path else page
            if not target.exists():
                yield f"{page.relative_to(ROOT)}: missing {url.path}"
            if url.fragment and target.is_file() and target.suffix == ".md":
                text = target.read_text()
                headings = re.findall(r"^#+\s+(.+)$", text, flags=re.M)
                anchors = re.findall(r'(?:id|name)="([^"]+)"', text)
                anchors += [re.sub(r"[^\w -]", "", heading.lower()).replace(" ", "-")
                            for heading in headings]
                if unquote(url.fragment) not in anchors:
                    yield f"{page.relative_to(ROOT)}: missing anchor {url.fragment}"


def verify_assets():
    names = EMBED.findall((ROOT / "src/startup.rs").read_text())
    expected = {f"assets/startup/rendered/{name}.{extension}"
                for name in names for extension in ("png", "ascii", "braille")}
    package = subprocess.check_output(
        ["cargo", "package", "--locked", "--allow-dirty", "--list"],
        cwd=ROOT, text=True,
    ).splitlines()
    for filename in sorted(expected - set(package)):
        yield f"Cargo package missing {filename}"
    for filename in package:
        private = Path(filename).name in {
            "credentials.toml", "credentials.lock", "history.jsonl", "session.toml"
        }
        if private or filename.startswith(("target/", "state/", "local/")):
            yield f"Unexpected packaged path {filename}"


if __name__ == "__main__":
    errors = [*verify_links(), *verify_assets()]
    if errors:
        sys.exit("\n".join(errors))
    print("Local links and packaged resources are valid")
