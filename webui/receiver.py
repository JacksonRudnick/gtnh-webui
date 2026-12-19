#!/usr/bin/env python3
import http.server
import json
import sys


class Handler(http.server.BaseHTTPRequestHandler):

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(length).decode("utf-8", "replace")
        print(self.command, self.path, flush=True)
        for name, value in self.headers.items():
            print(f"{name}: {value}")
        try:
            print(json.dumps(json.loads(body), indent=2), flush=True)
        except ValueError:
            print(body, flush=True)
        print("-" * 60, flush=True)
        response = b'{"ok":true}'
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(response)))
        self.end_headers()
        self.wfile.write(response)

    def log_message(self, format, *args):
        pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8787
    bind = sys.argv[2] if len(sys.argv) > 2 else "0.0.0.0"
    server = http.server.HTTPServer((bind, port), Handler)
    print(f"Listening on http://{bind}:{port}/ingest/round", flush=True)
    server.serve_forever()
