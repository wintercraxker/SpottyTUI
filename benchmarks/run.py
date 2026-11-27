#!/usr/bin/env python3
"""Compare two Spotty binaries on a private MPRIS session and a fixed PTY."""
import argparse
import fcntl
import hashlib
import http.server
import json
import os
from pathlib import Path
import platform
import pty
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
import zlib
from collections import deque

PATH = "/org/mpris/MediaPlayer2"
NAME = "org.mpris.MediaPlayer2.benchmark"
PLAYER = "org.mpris.MediaPlayer2.Player"
PROPS = "org.freedesktop.DBus.Properties"
TRACK = dict(track_name="Benchmark track", artist_name="Benchmark artist",
             album_name="Benchmark album", duration=240)
CLOCK = os.sysconf("SC_CLK_TCK")


def png():
    def chunk(name, value):
        return struct.pack(">I", len(value)) + name + value + struct.pack(">I", zlib.crc32(name + value))
    rows = b"".join(b"\x00" +
                    b"".join(bytes((x, y, x ^ y)) for x in range(256)) for y in range(256))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 256, 256, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def serve():
    import dbus
    import dbus.service
    from dbus.mainloop.glib import DBusGMainLoop
    from gi.repository import GLib

    DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    service = dbus.service.BusName(NAME, bus)
    state = {"playing": True, "index": 0, "start": time.monotonic(), "art": os.environ["SPOTTY_BENCH_ART"]}

    class Fixture(dbus.service.Object):
        reads = 0

        def values(self):
            index = state["index"]
            track = {
                "mpris:trackid": dbus.ObjectPath(f"/benchmark/track/{index}"),
                "mpris:length": dbus.Int64(240_000_000),
                "mpris:artUrl": dbus.String(state["art"] + "/" + str(index % 2)),
                "xesam:title": dbus.String("Alternate cue" if index % 2 else TRACK["track_name"]),
                "xesam:artist": dbus.Array([TRACK["artist_name"]], signature="s"),
                "xesam:album": dbus.String(TRACK["album_name"]),
            }
            return {"PlaybackStatus": dbus.String("Playing" if state["playing"] else "Paused"),
                    "Rate": dbus.Double(1), "Volume": dbus.Double(.65),
                    "Position": dbus.Int64(int((time.monotonic() - state["start"]) * 1e6) if state["playing"] else 0),
                    "CanControl": dbus.Boolean(True), "CanGoNext": dbus.Boolean(True),
                    "CanPlay": dbus.Boolean(True), "CanPause": dbus.Boolean(True),
                    "Metadata": dbus.Dictionary(track, signature="sv")}

        @dbus.service.method(PROPS, in_signature="s", out_signature="a{sv}")
        def GetAll(self, interface):
            if interface == PLAYER:
                self.reads += 1
                return self.values()
            return {"Identity": dbus.String("Benchmark")}

        @dbus.service.method(PROPS, in_signature="ss", out_signature="v")
        def Get(self, interface, name):
            return dbus.String("Benchmark") if name == "Identity" else self.values()[name]

        @dbus.service.signal(PROPS, signature="sa{sv}as")
        def PropertiesChanged(self, interface, changed, invalid):
            pass

        @dbus.service.method(PLAYER)
        def Next(self):
            state.update(index=state["index"] + 1, start=time.monotonic())
            self.PropertiesChanged(PLAYER, {"Metadata": self.values()["Metadata"]}, [])

        @dbus.service.method("org.spotty.Benchmark", in_signature="bi")
        def Reset(self, playing, index):
            state.update(playing=playing, index=index, start=time.monotonic())
            self.reads = 0

        @dbus.service.method("org.spotty.Benchmark", out_signature="i")
        def Reads(self):
            return self.reads

        @dbus.service.method("org.spotty.Benchmark")
        def Reconnect(self):
            def announce():
                bus.request_name(NAME)
                return GLib.SOURCE_REMOVE

            bus.release_name(NAME)
            GLib.timeout_add(240, announce)

    fixture = Fixture(service, PATH)
    print("ready", flush=True)
    GLib.MainLoop().run()


def sample(pid):
    """Read CPU ticks and RSS without starting a process per sample."""
    directory = Path(f"/proc/{pid}")
    try:
        fields = (directory / "stat").read_text().rsplit(")", 1)[1].split()
        ticks = int(fields[11]) + int(fields[12])
        rss = int(fields[21]) * os.sysconf("SC_PAGE_SIZE")
        children = (directory / "task" / str(pid) / "children").read_text().split()
        return ticks, rss, [int(child) for child in children]
    except (FileNotFoundError, ProcessLookupError):
        return 0, 0, []


def run(binary, args, env, duration, marker, width, height, nav=None, advance=None, interval=0, resize=False):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", height, width, 0, 0))
    start = time.monotonic()
    proc = subprocess.Popen([binary, *args], stdin=slave, stdout=slave, stderr=slave, env=env)
    os.close(slave)
    boot = None
    output = b""
    total_bytes = pty_reads = frames = 0
    cursor_hide = b"\x1b[?25l"
    frame_tail = b""
    main_cpu = main_base = peak = max_children = aux_rss = 0
    child_stats = {}
    before = {}
    latencies = []
    measurement = None
    next_sample = 0
    next_key = 0
    key_time = None
    key_index = 0
    key_marker = b""
    first_rss = last_rss = track_changes = 0
    next_track = interval
    resizes = 0
    next_resize = 1
    sampled_rss_total = sampled_rss_count = 0
    initial_samples = []
    final_samples = deque()
    try:
        while time.monotonic() - start < duration + 12:
            now = time.monotonic()
            if measurement and now - measurement >= duration:
                break
            if advance and measurement and now - measurement >= next_track:
                advance()
                track_changes += 1
                next_track += interval
            if resize and measurement and now - measurement >= next_resize:
                resizes += 1
                factor = resizes % 2
                fcntl.ioctl(master, termios.TIOCSWINSZ,
                            struct.pack("HHHH", height - 4 * factor, width - 20 * factor, 0, 0))
                proc.send_signal(signal.SIGWINCH)
                next_resize += 1
            if key_time is not None and now - key_time >= .8:
                key_time = None
            if nav and measurement and key_time is None and now >= next_key:
                key, key_marker = nav[key_index % len(nav)]
                key_index += 1
                output = b""
                os.write(master, key)
                key_time = now
                next_key = now + 1
            if select.select([master], [], [], .03)[0]:
                try:
                    data = os.read(master, 64 * 1024)
                except OSError:
                    break
                if measurement:
                    total_bytes += len(data)
                    pty_reads += 1
                    combined = frame_tail + data
                    frames += combined.count(cursor_hide)
                    frame_tail = combined[-(len(cursor_hide) - 1):]
                output = (output + data)[-128 * 1024:]
                if boot is None and marker in output:
                    boot = (time.monotonic() - start) * 1000
                if key_time is not None and any(marker in output for marker in (
                    key_marker if isinstance(key_marker, tuple) else (key_marker,))):
                    latencies.append((time.monotonic() - key_time) * 1000)
                    key_time = None
            if not measurement and boot is not None and now - start >= max(.5, boot / 1000):
                measurement = now
                main_base, first_rss, children = sample(proc.pid)
                before = {child: sample(child)[0] for child in children}
            if measurement and now >= next_sample:
                main_cpu, rss, children = sample(proc.pid)
                if rss:
                    last_rss = rss
                    sampled_rss_count += 1
                    sampled_rss_total += rss
                    if now - measurement <= 30:
                        initial_samples.append(rss)
                    final_samples.append((now, rss))
                    while final_samples and now - final_samples[0][0] > 30:
                        final_samples.popleft()
                peak = max(peak, rss)
                max_children = max(max_children, len(children))
                ticks = 0
                for child in children:
                    child_cpu, child_rss, _ = sample(child)
                    child_stats[child] = child_cpu
                    ticks += child_rss
                aux_rss = max(aux_rss, ticks)
                next_sample = now + .15
        if boot is None or measurement is None:
            raise RuntimeError(f"entry screen missing for {args}")
        elapsed = time.monotonic() - measurement
        if elapsed < duration or proc.poll() is not None:
            raise RuntimeError(f"entry screen exited before the sample completed for {args}")
        initial_average = sum(initial_samples) / max(1, len(initial_samples))
        final_average = sum(rss for _, rss in final_samples) / max(1, len(final_samples))
        return dict(first_frame_ms=round(boot, 2), measured_seconds=round(elapsed, 2),
                    cpu_pct=round(100 * max(0, main_cpu - main_base) / CLOCK / elapsed, 2),
                    peak_sampled_rss_mib=round(peak / 2**20, 2),
                    mean_sampled_rss_mib=round(sampled_rss_total / max(1, sampled_rss_count) / 2**20, 2),
                    first_sampled_rss_mib=round(first_rss / 2**20, 2),
                    last_sampled_rss_mib=round(last_rss / 2**20, 2),
                    rss_growth_mib=round((final_average - initial_average) / 2**20, 2),
                    scheduled_track_changes=track_changes, resizes=resizes,
                    aux_cpu_pct=round(100 * sum(max(0, ticks - before.get(pid, 0)) for pid, ticks in child_stats.items()) / CLOCK / elapsed, 2),
                    aux_peak_rss_mib=round(aux_rss / 2**20, 2), aux_count=max_children,
                    pty_bytes=total_bytes, pty_reads=pty_reads, rendered_frames=frames, interaction_attempts=key_index, interaction_ms=[round(x, 2) for x in latencies])
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=4)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
        os.close(master)


def main():
    import dbus

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", nargs="+", type=Path)
    parser.add_argument("--case", action="append", help="Measure only selected named scenarios")
    parser.add_argument("--save", type=Path, help="Write partial JSON after each scenario")
    parser.add_argument("--seconds", type=float, default=20)
    parser.add_argument("--long", type=float, default=180)
    parser.add_argument("--long-switch-every", type=float, default=60,
                        help="Change tracks every N seconds during prolonged playback (0 disables it)")
    parser.add_argument("--live-audio", metavar="PLAYER", help="Play this playerctl target only during Spectrum; restore paused state")
    parser.add_argument("--width", type=int, default=104)
    parser.add_argument("--height", type=int, default=28)
    options = parser.parse_args()
    if options.long_switch_every < 0 or options.long <= 0 or options.seconds <= 0:
        parser.error("sample durations must be positive and the track interval must be nonnegative")
    def interrupt(_signum, _frame):
        raise SystemExit(143)

    signal.signal(signal.SIGTERM, interrupt)
    image = png()
    hits = []

    class Cover(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            hits.append(self.path)
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.send_header("Content-Length", str(len(image)))
            self.end_headers()
            self.wfile.write(image)

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Cover)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    env = dict(os.environ, TERM="xterm-256color", TERM_PROGRAM="spotty-benchmark",
               SPOTTY_BENCH_ART=f"http://127.0.0.1:{server.server_port}")
    for key in list(env):
        if key in ("NO_COLOR", "DBUS_SESSION_BUS_ADDRESS", "SPOTTY_GRAPHICS") or key.startswith(
                ("SPOTTY_LASTFM_", "SPOTTY_DISCORD_", "SPOTTY_TEST_")):
            env.pop(key, None)
    bus = subprocess.Popen(["dbus-daemon", "--session", "--nofork", "--print-address=1"],
                           stdout=subprocess.PIPE, text=True)
    env["DBUS_SESSION_BUS_ADDRESS"] = bus.stdout.readline().strip()
    fixture = subprocess.Popen([sys.executable, __file__, "--serve"], env=env,
                               stdout=subprocess.PIPE, text=True)
    try:
        if fixture.stdout.readline().strip() != "ready":
            raise RuntimeError("MPRIS fixture could not start")
        connection = dbus.bus.BusConnection(env["DBUS_SESSION_BUS_ADDRESS"])
        control = dbus.Interface(connection.get_object(NAME, PATH), "org.spotty.Benchmark")
        cases = [
            ("cold", [], b"Start Player", False, True, None),
            ("cached", [], b"Start Player", False, True, None),
            ("idle", [], b"Start Player", False, False, None),
            ("paused", ["--view", "classic"], b"Benchmark track", True, False, None),
            ("classic", ["--view", "classic"], b"Benchmark track", True, True, None),
            ("spectrum", ["--view", "spectrum"], b"Benchmark track", True, True, None),
            ("lyrics", ["lyrics"], b"Bench lyric", True, True, None),
            ("track-change", ["--view", "classic"], b"Benchmark track", True, True,
             [(b"n", b"Altern"), (b"n", b"Benchm")]),
            ("navigation", [], b"Start Player", False, True,
             [(b"\r", b"Space"), (b"m", (b"MAIN MENU", b"NAVIGATION", b"Resume Player"))]),
            ("reconnect", ["--view", "classic"], b"Benchmark track", True, True, None),
            ("resize", ["--view", "classic"], b"Benchmark track", True, True, None),
            ("integrations-enabled", ["--view", "classic"], b"Benchmark track", True, True, None),
            ("prolonged", ["--view", "classic"], b"Benchmark track", True, True, None),
        ]
        if options.case:
            known = {case[0] for case in cases}
            unknown = set(options.case) - known
            if unknown:
                parser.error(f"unknown cases: {', '.join(sorted(unknown))}")
        report = {"environment": platform.platform(), "cpu": next((m[1].strip() for m in
            (line.split(":", 1) for line in Path("/proc/cpuinfo").read_text().splitlines())
            if m[0].strip() == "model name"), platform.machine()),
            "terminal": [options.width, options.height], "live_audio": options.live_audio,
            "long_switch_every": options.long_switch_every, "cases": {}}
        for binary in options.binaries:
            binary = str(binary.resolve())
            version = subprocess.check_output([binary, "--version"], text=True).strip()
            report.setdefault("binaries", {})[version] = hashlib.sha256(Path(binary).read_bytes()).hexdigest()
            report["cases"][version] = {}
            with tempfile.TemporaryDirectory(prefix="spotty-bench-") as scratch:
                root = Path(scratch)
                cfg = root / "config.toml"
                for name, args, marker, active, playing, nav in cases:
                    if options.case and name not in options.case:
                        continue
                    if name in ("cold", "cached"):
                        active = True
                    cfg.write_text("[general]\npreferred_player = '" + ("benchmark" if active else "missing") + "'\n"
                                   "[artwork]\nenabled = " + ("true" if active else "false") + "\n")
                    if name == "integrations-enabled":
                        with cfg.open("a") as settings:
                            settings.write("[lastfm]\nenabled = true\n[discord]\nenabled = true\n")
                    if name == "idle":
                        fixture.terminate()
                        fixture.wait()
                    if name != "idle" and fixture.poll() is not None:
                        fixture = subprocess.Popen([sys.executable, __file__, "--serve"], env=env,
                                                   stdout=subprocess.PIPE, text=True)
                        if fixture.stdout.readline().strip() != "ready":
                            raise RuntimeError("MPRIS fixture did not reconnect")
                        control = dbus.Interface(connection.get_object(NAME, PATH), "org.spotty.Benchmark")
                    if name != "idle":
                        control.Reset(dbus.Boolean(playing), dbus.Int32(0))
                    variables = dict(env, XDG_CONFIG_HOME=str(root/"config"), XDG_STATE_HOME=str(root/"state"),
                                     XDG_CACHE_HOME=str(root/"cache"))
                    cache = root / "cache/spotty-tui/lyrics-v1"
                    cache.mkdir(parents=True, exist_ok=True)
                    key = hashlib.sha256(json.dumps(TRACK, separators=(",", ":")).encode()).hexdigest()
                    (cache / f"{key}.json").write_text(json.dumps({
                        "instrumental": False, "syncedLyrics": "\n".join(
                            f"[{index // 60:02}:{index % 60:02}.00]Bench lyric {index}"
                            for index in range(0, 240, 2))}))
                    if name in ("cached", "prolonged") and "cold" not in report["cases"][version]:
                        run(binary, [*args, "--config", str(cfg)], variables, 1, marker,
                            options.width, options.height)
                        control.Reset(dbus.Boolean(playing), dbus.Int32(0))
                    requests = len(hits)
                    duration = options.long if name == "prolonged" else options.seconds
                    player = (["playerctl", "-p", options.live_audio]
                              if options.live_audio and name == "spectrum" else None)
                    restore_pause = player and subprocess.check_output(
                        [*player, "status"], text=True).strip() != "Playing"
                    if restore_pause:
                        subprocess.run([*player, "play"], check=True)
                    try:
                        if name == "reconnect":
                            advance, interval = control.Reconnect, 2
                        elif name == "prolonged" and options.long_switch_every:
                            advance = dbus.Interface(connection.get_object(NAME, PATH), PLAYER).Next
                            interval = options.long_switch_every
                        else:
                            advance, interval = None, 0
                        result = run(binary, [*args, "--config", str(cfg)], variables, duration,
                                     marker, options.width, options.height, nav, advance, interval,
                                     resize=name == "resize")
                    finally:
                        if restore_pause:
                            subprocess.run([*player, "pause"], check=True)
                    result["artwork_http_requests"] = len(hits) - requests
                    if name == "reconnect":
                        result["scheduled_reconnections"] = result.pop("scheduled_track_changes")
                    result["mpris_get_all"] = int(control.Reads()) if name != "idle" else 0
                    result["cache_bytes"] = sum(f.stat().st_size for f in (root/"cache").rglob("*") if f.is_file())
                    report["cases"][version][name] = result
                    if options.save:
                        pending = options.save.with_suffix(".tmp")
                        pending.write_text(json.dumps(report, indent=2) + "\n")
                        pending.replace(options.save)
                    print(f"{version}: {name} finished", file=sys.stderr)
        print(json.dumps(report, indent=2))
    finally:
        if fixture.poll() is None:
            fixture.terminate()
            fixture.wait()
        bus.terminate()
        bus.wait()
        server.shutdown()


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--serve":
        serve()
    else:
        main()
