"""Optional Alara peer-to-peer companion. Only explicitly selected torrents are opened."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re
import secrets
import subprocess
import tempfile
import threading
import time

import libtorrent as lt

MEDIA = set(".mkv .webm .mp4 .mov .avi .m4v .mpeg .mpg .ts .ogg .mp3 .m4a .wav .flac .opus".split())


def session():
    client = lt.session(dict(enable_lsd=False, enable_upnp=False, enable_natpmp=False,
                             enable_dht=True, ssrf_mitigation=True, apply_ip_filter_to_trackers=True,
                             listen_interfaces="0.0.0.0:0", connections_limit=45))
    blocked = lt.ip_filter()
    for start, end in [("0.0.0.0","0.255.255.255"),("10.0.0.0","10.255.255.255"),
                       ("127.0.0.0","127.255.255.255"),("169.254.0.0","169.254.255.255"),
                       ("172.16.0.0","172.31.255.255"),("192.168.0.0","192.168.255.255"),
                       ("::","::1"),("fc00::","fdff:ffff:ffff:ffff:ffff:ffff:ffff:ffff"),
                       ("fe80::","febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff")]:
        blocked.add_rule(start, end, 1)
    client.set_ip_filter(blocked)
    return client


def bridge(handle, info, index, path):
    """Expose just one verified file, including seek requests, on a random loopback port."""
    files = info.files()
    size = files.file_size(index)
    offset = files.file_offset(index)
    piece_size = info.piece_length()
    token = secrets.token_hex(24)
    done = threading.Event()

    class Stream(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_HEAD(self):
            self.serve(False)

        def do_GET(self):
            try:
                self.serve(True)
            except (ConnectionError, TimeoutError):
                pass

        def serve(self, body):
            if self.path != "/" + token:
                return self.send_error(404)
            start, stop = 0, size
            requested = self.headers.get("Range")
            if requested:
                parts = re.fullmatch(r"bytes=(\d+)-(\d*)", requested)
                if not parts:
                    return self.send_error(416)
                start = int(parts[1])
                if parts[2]:
                    stop = min(size, int(parts[2]) + 1)
                if not 0 <= start < stop:
                    return self.send_error(416)
            self.send_response(206 if requested else 200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Length", str(stop - start))
            if requested:
                self.send_header("Content-Range", f"bytes {start}-{stop-1}/{size}")
            self.end_headers()
            if not body:
                return
            self.connection.settimeout(15)
            while start < stop and not done.is_set():
                piece, inside = divmod(start + offset, piece_size)
                length = min(stop-start, piece_size-inside, 512*1024)
                if not handle.have_piece(piece):
                    for j in range(min(12, (stop + offset - 1)//piece_size - piece + 1)):
                        if not handle.have_piece(piece+j):
                            handle.set_piece_deadline(piece+j, j*250)
                until = time.monotonic()+120
                while not handle.have_piece(piece):
                    if done.wait(0.1) or time.monotonic() > until:
                        return
                # Disk writes can finish just after verification.
                while True:
                    try:
                        with path.open("rb") as media:
                            media.seek(start)
                            data = media.read(length)
                    except OSError:
                        data = b""
                    if len(data) == length:
                        break
                    if done.wait(0.05) or time.monotonic() > until:
                        return
                self.wfile.write(data)
                start += length

    server = ThreadingHTTPServer(("127.0.0.1", 0), Stream)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, token, done


def prepare(info, index, folder):
    files = info.files()
    count = files.num_files()
    if any(files.file_flags(i) & lt.file_storage.flag_symlink for i in range(count)):
        raise ValueError("Torrents with symbolic links are unsupported")
    for i in range(count):
        info.rename_file(i, f"part-{i}.bin")
    params = lt.add_torrent_params()
    params.ti = info
    params.save_path = str(folder)
    params.flags |= lt.torrent_flags.override_web_seeds | lt.torrent_flags.sequential_download
    params.file_priorities = [4 if i == index else 0 for i in range(count)]
    return params


def run():
    # The optional embedded Python distribution has no Tk runtime.
    import os
    picker = Path(os.environ["SystemRoot"])/"System32/WindowsPowerShell/v1.0/powershell.exe"
    file = subprocess.check_output([picker, "-NoProfile", "-STA", "-Command", """
        [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
        Add-Type -AssemblyName System.Windows.Forms
        $open = New-Object System.Windows.Forms.OpenFileDialog
        $open.Filter = 'Torrent files|*.torrent'
        if ($open.ShowDialog() -eq 'OK') { $open.FileName }
    """], encoding="utf-8-sig").strip()
    if not file:
        return
    if Path(file).stat().st_size > 16*1024*1024:
        raise ValueError("Torrent metadata exceeds 16 MiB")
    info = lt.torrent_info(file)
    files = info.files()
    choices = sorted((i for i in range(files.num_files())
                      if Path(files.file_name(i)).suffix.lower() in MEDIA and files.file_size(i)),
                     key=files.file_size, reverse=True)
    if not choices:
        raise ValueError("No supported media in this torrent")
    index = choices[0]
    if len(choices)>1:
        for n, i in enumerate(choices):
            print(f"{n+1}. {ascii(files.file_name(i))}")
        answer = input("File number, or Enter to cancel: ").strip()
        if not answer.isdecimal() or not 1 <= int(answer) <= len(choices):
            return
        index = choices[int(answer)-1]
    print(f"{ascii(files.file_name(index))} · {files.file_size(index)/2**30:.2f} GiB plus piece overhead.")
    print("Peers see your IP address and receive pieces until you close the stream window.")
    print("Only stream media you have permission to share.")
    if input("Type YES to continue: ").strip().upper() != "YES":
        return
    with tempfile.TemporaryDirectory(prefix="alara-") as folder:
        params = prepare(info, index, folder)
        client = session()
        handle = client.add_torrent(params)
        srv, token, done = bridge(handle, info, index, Path(folder)/f"part-{index}.bin")
        try:
            print("Waiting for peers. Close the new player window to stop sharing.", flush=True)
            subprocess.run([Path(__file__).with_name("alara.exe"), "--torrent-stream",
                            str(srv.server_port), token], check=True)
        finally:
            done.set()
            srv.shutdown()
            srv.server_close()
            client.remove_torrent(handle)
            del client


if __name__ == "__main__":
    run()
