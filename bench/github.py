"""A pretended GitHub on this machine: github.py <file.byp[,file.byp]> <tag> [port] [number of the project] [its name today]. Set BYP_GITHUB=http://127.0.0.1:<port> for byp."""
import hashlib, http.server, json, pathlib, sys

files, tag = {pathlib.Path(f).name: pathlib.Path(f).read_bytes() for f in sys.argv[1].split(",") if f}, sys.argv[2]
port = int(sys.argv[3]) if len(sys.argv) > 3 else 58290
number = int(sys.argv[4]) if len(sys.argv) > 4 else 7
name = sys.argv[5] if len(sys.argv) > 5 else "demo/project"


class Answer(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/file/") and self.path[6:] in files:
            return self.send(200, files[self.path[6:]])
        if self.path == "/repos/demo/project":
            return self.send(200, json.dumps({"id": number, "full_name": name}).encode())
        if self.path in ("/repos/demo/project/releases/latest", f"/repos/demo/project/releases/tags/{tag}"):
            assets = [{"name": n, "browser_download_url": f"http://127.0.0.1:{port}/file/{n}", "digest": "sha256:" + hashlib.sha256(b).hexdigest()} for n, b in files.items()]
            return self.send(200, json.dumps({"tag_name": tag, "body": "- something new", "published_at": "2026-12-22T00:00:00Z", "assets": assets}).encode())
        self.send(404, b"{}")

    def send(self, code, data):
        self.send_response(code)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *_):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", port), Answer).serve_forever()
