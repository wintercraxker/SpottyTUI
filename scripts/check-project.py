#!/usr/bin/env python3
"""Check bundled startup assets and local Markdown references."""
from pathlib import Path
import os
import re
import subprocess
import sys
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
LINK = re.compile(r"(?:\]\(([^()\s]+)\)|(?:href|src)=\"([^\"]+)\")")
EMBED = re.compile(r'expression!\("([a-z0-9-]+)"\)')
LANGUAGES = ("zh-CN", "zh-TW", "ja", "ko", "es", "fr", "de", "pt-BR", "ru")
LANGUAGE_ENTRY = re.compile(r'<strong>([^<]+)</strong>|<a href="([^"]+)">([^<]+)</a>')


def verify_links():
    for page in sorted([*ROOT.glob("*.md"), *(ROOT / "docs").glob("*.md"),
                        *(ROOT / "docs/i18n").glob("*.md"),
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


def verify_readme_translations():
    readmes = [ROOT / "README.md", *(
        ROOT / f"docs/i18n/README.{language}.md" for language in LANGUAGES
    )]
    english_selector, _, english_body = readmes[0].read_text().partition("</p>")
    names = [active or label for active, _, label in LANGUAGE_ENTRY.findall(english_selector)]
    if len(names) != len(readmes) or len(set(names)) != len(readmes):
        yield "README.md: expected one selector entry for every language"
        return

    def code(body):
        return re.findall(r"```[^\n]*\n.*?\n```|`[^`\n]+`", body, flags=re.S)

    def links(page, body):
        destinations = []
        for markdown, html in LINK.findall(body):
            target = urlsplit(markdown or html)
            if target.scheme or target.netloc:
                destinations.append(markdown or html)
            elif target.path:
                destinations.append((page.parent / unquote(target.path)).resolve())
        return destinations

    for selected, page in enumerate(readmes):
        relative = page.relative_to(ROOT)
        if not page.is_file():
            yield f"{relative}: missing translation"
            continue
        selector, _, body = page.read_text().partition("</p>")
        expected = [
            (name, "", "") if index == selected
            else ("", os.path.relpath(other, page.parent), name)
            for index, (other, name) in enumerate(zip(readmes, names))
        ]
        if not selector.startswith('<p align="center">') or LANGUAGE_ENTRY.findall(selector) != expected:
            yield f"{relative}: incorrect language selector"
        if selected == 0:
            continue
        if code(body) != code(english_body):
            yield f"{relative}: commands or inline code differ from English"
        if links(page, body) != links(readmes[0], english_body):
            yield f"{relative}: linked resources differ from English"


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
    errors = [*verify_links(), *verify_readme_translations(), *verify_assets()]
    if errors:
        sys.exit("\n".join(errors))
    print("Local links and packaged resources are valid")
