"""Loopback integration tests for a CLI built with either TLS backend.

Run: python3 tests/local_tls.py target/debug/zte-cpe-rs
Requires Python 3 and the OpenSSL command-line tool.
"""

import http.server
import os
from pathlib import Path
import ssl
import subprocess
import sys
import tempfile
import threading


class Router(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        self.server.calls += 1
        if self.server.redirect and self.path != "/redirect-target":
            self.send_response(307)
            self.send_header("Location", "/redirect-target")
            self.end_headers()
        else:
            self.send_error(403)


def make_certificate(directory, name, hostname):
    pem = directory / f"{name}.pem"
    key = directory / f"{name}.key"
    subprocess.run(
        [
            "openssl", "req", "-newkey", "rsa:2048", "-nodes", "-x509",
            "-subj", f"/CN={hostname}", "-addext", f"subjectAltName=DNS:{hostname}",
            "-addext", "basicConstraints=critical,CA:FALSE", "-days", "1",
            "-keyout", str(key), "-out", str(pem),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    return pem, key


def main():
    binary = str(Path(sys.argv[1]).resolve())
    env = {k: v for k, v in os.environ.items() if not k.lower().endswith("_proxy")}
    env["NO_PROXY"] = "*"
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        ca, key = make_certificate(directory, "router", "localhost")
        wrong_ca, _ = make_certificate(directory, "other", "localhost")
        with http.server.HTTPServer(("127.0.0.1", 0), Router) as server:
            server.calls = 0
            server.redirect = False
            ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            ctx.load_cert_chain(ca, key)
            server.socket = ctx.wrap_socket(server.socket, server_side=True)
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            checks = 0

            def check(host, expected_calls, *options, warning=False, error=None, model="g5ts"):
                nonlocal checks
                before = server.calls
                result = subprocess.run(
                    [
                        binary, "--model", model, "--url", f"{host}:{server.server_port}",
                        "--password", "synthetic-test-password", *map(str, options), "status",
                    ],
                    env=env,
                    timeout=10,
                    capture_output=True,
                    text=True,
                )
                assert result.returncode != 0, "Mock router must refuse login"
                assert not result.stdout
                assert "synthetic-test-password" not in result.stderr
                assert ("WARNING: --insecure" in result.stderr) == warning, result.stderr
                assert server.calls - before == expected_calls, result.stderr
                if error:
                    assert error in result.stderr, result.stderr
                checks += 1

            try:
                # A request reaching the server proves the TLS handshake succeeded.
                check("https://localhost", 0)
                check("https://localhost", 1, "--ca-cert", ca)
                server.redirect = True
                check("https://localhost", 1, "--ca-cert", ca)
                server.redirect = False
                check("https://127.0.0.1", 0, "--ca-cert", ca)
                check("https://localhost", 0, "--ca-cert", wrong_ca)
                check("https://localhost", 0, "--ca-cert", directory / "missing.pem",
                      error="Failed to read the CA certificate")
                check("https://localhost", 1, "--insecure", warning=True)
                check("https://127.0.0.1", 1, "-k", warning=True)
                check("https://localhost", 0)
                check("https://localhost", 0, "--ca-cert", ca, "-k", error="--ca-cert")
                check("http://localhost", 0, error="G5TS requires an HTTPS URL")
                check("http://localhost", 0, "-k", warning=True,
                      error="G5TS requires an HTTPS URL")
                check("https://localhost", 0, "-k", model="mf289f",
                      error="only supported for G5TS")
            finally:
                server.shutdown()
                thread.join()
    print(f"{checks} TLS loopback checks passed")


if __name__ == "__main__":
    main()
