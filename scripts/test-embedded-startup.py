#!/usr/bin/env python3
"""Check that an installed binary can send its portraits from any directory."""
from pathlib import Path
import fcntl
import os
import pty
import select
import struct
import subprocess
import sys
import tempfile
import termios
import time


def capture(binary, directory, config, graphics):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))

    def attach_terminal():
        os.setsid()
        fcntl.ioctl(0, termios.TIOCSCTTY)

    environment = {
        key: value for key, value in os.environ.items()
        if key not in {"STY", "TMUX", "TERM_PROGRAM"}
    }
    environment.update(
        TERM="xterm-256color", SPOTTY_GRAPHICS=graphics,
        XDG_CONFIG_HOME=str(directory / "config"),
        XDG_CACHE_HOME=str(directory / "cache"),
        XDG_STATE_HOME=str(directory / "state"),
    )
    with subprocess.Popen(
        [str(binary), "--config", str(config)], cwd=directory,
        stdin=slave, stdout=slave, stderr=slave, env=environment,
        preexec_fn=attach_terminal,
    ) as spotty:
        os.close(slave)
        output = bytearray()
        deadline = time.monotonic() + 10
        try:
            while b"Start Player" not in output and time.monotonic() < deadline:
                if select.select([master], [], [], 0.1)[0]:
                    output.extend(os.read(master, 65536))
            assert b"Start Player" in output, "Installed launcher did not open"
        finally:
            spotty.terminate()
            while spotty.poll() is None and time.monotonic() < deadline:
                if select.select([master], [], [], 0.1)[0]:
                    try:
                        os.read(master, 65536)
                    except OSError:
                        break
            if spotty.poll() is None:
                try:
                    spotty.wait(timeout=1)
                except subprocess.TimeoutExpired:
                    spotty.kill()
            os.close(master)
    return bytes(output)


def main(binary):
    with tempfile.TemporaryDirectory(prefix="spotty-embedded-") as scratch:
        directory = Path(scratch)
        config = directory / "config.toml"
        config.write_text(
            '[general]\nsetup_completed=true\n[startup]\n'
            'mascot="png"\nminimum_ms=600\n'
        )
        graphics = capture(binary, directory, config, "kitty")
        assert b"\x1b_Ga=t,f=100" in graphics, "Kitty portrait was not sent"
        fallback = capture(binary, directory, config, "blocks")
        assert b"\x1b_G" not in fallback, "Text fallback sent a Kitty graphic"
        assert any("\u2801" <= char <= "\u28ff" for char in fallback.decode(errors="replace")), (
            "PNG fallback did not draw the bundled Braille portrait"
        )
    print("The installed Kitty portrait and Braille fallback work outside the checkout")


if __name__ == "__main__":
    main(Path(sys.argv[1]).absolute())
