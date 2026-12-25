#!/usr/bin/env python3
import argparse
import json
import os
import platform
import subprocess
import sys
import threading
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path


def exe_name(base: str) -> str:
    return f"{base}.exe" if platform.system() == "Windows" else base


def main() -> int:
    parser = argparse.ArgumentParser(description="End-to-end verification for multiclock-rs")
    parser.add_argument("--bin-dir", required=True, help="Directory containing compiled binaries")
    args = parser.parse_args()

    bin_dir = Path(args.bin_dir).resolve()
    cli_bin = bin_dir / exe_name("multiclock")
    tray_bin = bin_dir / exe_name("multiclock-tray")
    if not cli_bin.exists():
        print(f"Missing CLI binary: {cli_bin}", file=sys.stderr)
        return 1

    requests_seen = []
    timer_id = "11223344-5566-7788-99aa-bbccddeeff00"

    class MockHandler(BaseHTTPRequestHandler):
        def log_message(self, format, *a):
            pass

        def _read_body(self):
            length = int(self.headers.get("Content-Length", "0"))
            return self.rfile.read(length).decode("utf-8") if length > 0 else ""

        def _respond(self, code, payload):
            raw = json.dumps(payload).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

        def _handle(self, method):
            body = self._read_body()
            requests_seen.append(
                {
                    "method": method,
                    "path": self.path,
                    "has_api_key": self.headers.get("X-API-Key") == "test-key-123",
                    "body": body,
                }
            )
            if method == "GET" and self.path == "/api/timers":
                return self._respond(
                    200,
                    {
                        "timers": [
                            {
                                "timer_id": timer_id,
                                "client_name": "Acme",
                                "task_description": "Rust port",
                                "status": "running",
                                "started_at": "2026-12-25T10:00:00Z",
                                "elapsed_seconds": 3660,
                                "hourly_rate": 150.0,
                                "amount_so_far": 152.5,
                            }
                        ]
                    },
                )
            if method == "POST" and self.path == "/api/timers":
                return self._respond(201, {"timer_id": timer_id})
            if method == "DELETE" and self.path == f"/api/timers/{timer_id}":
                return self._respond(
                    200,
                    {
                        "client_name": "Acme",
                        "duration_formatted": "1h 1m",
                        "amount_earned": 152.5,
                    },
                )
            if method == "POST" and self.path.startswith("/api/timers/"):
                return self._respond(200, {"ok": True})
            if method == "PATCH" and self.path == f"/api/timers/{timer_id}":
                return self._respond(200, {"ok": True})
            if method == "POST" and self.path == "/api/log":
                return self._respond(200, {"date": "2026-12-25", "amount_earned": 75.0})
            if method == "GET" and self.path.startswith("/api/summary"):
                return self._respond(
                    200,
                    {
                        "total_hours": 2.5,
                        "total_earnings": 375.0,
                        "total_sessions": 2,
                        "breakdown": [
                            {"group": "Acme", "sessions": 2, "hours": 2.5, "amount": 375.0}
                        ],
                    },
                )
            if method == "GET" and self.path.startswith("/api/export"):
                return self._respond(
                    200,
                    {
                        "csv": "client,hours\nAcme,2.5",
                        "count": 2,
                        "total_hours": "2.50",
                        "total_amount": "375.00",
                    },
                )
            if method == "GET" and self.path == "/api/clients":
                return self._respond(
                    200, {"clients": [{"name": "Acme", "default_hourly_rate": 150.0}]}
                )
            return self._respond(404, {"error": f"unhandled {method} {self.path}"})

        def do_GET(self):
            self._handle("GET")

        def do_POST(self):
            self._handle("POST")

        def do_PATCH(self):
            self._handle("PATCH")

        def do_DELETE(self):
            self._handle("DELETE")

    server = HTTPServer(("127.0.0.1", 0), MockHandler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()

    evidence_dir = Path("artifacts/verify-evidence")
    evidence_dir.mkdir(parents=True, exist_ok=True)
    report_path = evidence_dir / "verify-report.json"

    steps = []
    try:
        env = os.environ.copy()
        env["MULTICLOCK_URL"] = f"http://127.0.0.1:{port}"
        env["MULTICLOCK_API_KEY"] = "test-key-123"

        def check(argv, expect_rc=0, expect_sub=None):
            proc = subprocess.run(argv, env=env, capture_output=True, text=True, check=False)
            res = {
                "cmd": argv,
                "returncode": proc.returncode,
                "stdout": proc.stdout,
                "stderr": proc.stderr,
            }
            steps.append(res)
            if res["returncode"] != expect_rc:
                raise AssertionError(f"Expected rc={expect_rc}, got {res}")
            if expect_sub is not None and expect_sub not in res["stdout"]:
                raise AssertionError(f"Missing {expect_sub!r} in stdout: {res}")
            assert "test-key-123" not in res["stdout"]
            return res

        check([str(cli_bin), "--version"], 0, "multiclock ")
        check([str(cli_bin), "--doctor"], 0, "url_configured=true")
        check([str(cli_bin), "start", "Acme", 'Build "Rust"', "150", "--notes", "clean"], 0, "Started: 11223344")
        check([str(cli_bin), "list"], 0, "Rust port")
        check([str(cli_bin), "list", "--json"], 0, timer_id)
        check([str(cli_bin), "pause", "1122"], 0, "Paused: 11223344")
        check([str(cli_bin), "resume", "1122"], 0, "Resumed: 11223344")
        check([str(cli_bin), "edit", "1122", "--desc", "Updated", "--rate", "175"], 0, "Updated: 11223344")
        check([str(cli_bin), "pause-all"], 0, "true")
        check([str(cli_bin), "resume-all"], 0, "true")
        check([str(cli_bin), "archive", "1122"], 0, "Archived: 11223344")
        check([str(cli_bin), "unarchive", "1122"], 0, "Unarchived: 11223344")
        check([str(cli_bin), "stop", "1122"], 0, "Stopped: Acme")
        check([str(cli_bin), "log", "Acme", "Review", "150", "30"], 0, "Logged: Acme")
        check([str(cli_bin), "summary", "--from", "2026-12-01", "--to", "2026-12-31"], 0, "TOTAL")
        check([str(cli_bin), "export", "--from", "2026-12-01", "--to", "2026-12-31"], 0, "Acme,2.5")
        check([str(cli_bin), "clients"], 0, "Acme")

        tray_info = None
        if tray_bin.exists():
            check([str(tray_bin), "--version"], 0, "multiclock-tray ")
            check([str(tray_bin), "--doctor"], 0, "ok version=")
            check([str(tray_bin), "--self-test"], 0, "self-test ok")
            tray_info = {"path": str(tray_bin), "size_bytes": tray_bin.stat().st_size}

        mutations = [r for r in requests_seen if r["method"] in ("POST", "PATCH", "DELETE")]
        assert len(mutations) >= 9 and all(r["has_api_key"] for r in mutations)

        report = {
            "status": "PASS",
            "timestamp_utc": datetime.now(timezone.utc).isoformat(),
            "platform": platform.platform(),
            "cli_binary": {"path": str(cli_bin), "size_bytes": cli_bin.stat().st_size},
            "tray_binary": tray_info,
            "http_requests_captured": len(requests_seen),
            "steps_executed": len(steps),
            "steps": steps,
        }
        report_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(f"PASS: verified {len(steps)} steps and {len(requests_seen)} HTTP requests, proof saved to {report_path}")
        return 0
    finally:
        server.shutdown()
        server.server_close()
        if not report_path.exists():
            print("ERROR: proof artifact missing after cleanup", file=sys.stderr)
            return 1


if __name__ == "__main__":
    sys.exit(main())
