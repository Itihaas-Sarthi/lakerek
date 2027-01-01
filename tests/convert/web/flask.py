# A tiny stand-in for the real `flask`, with only what bills_api.py uses, so the test needs nothing from the internet
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qsl, unquote, urlsplit


class Stop(Exception):
    pass


class Args(dict):
    def get(self, key, default=None, type=None):
        try:
            return type(self[key]) if type and key in self else dict.get(self, key, default)
        except ValueError:
            return default


class Request:
    def get_json(self):
        return json.loads(self.sent or "null")


request = Request()


def jsonify(x):
    return x


def abort(status, description=""):
    raise Stop(status, {"error": description})


class Flask:
    def __init__(self, name):
        self.routes = []

    def route(self, path, methods=("GET",)):
        def keep(f):
            self.routes.append((methods[0], path.split("/"), f))
            return f
        return keep

    def get(self, path):
        return self.route(path, ["GET"])

    def post(self, path):
        return self.route(path, ["POST"])

    def run(self, port):
        routes = self.routes

        class Answer(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def go(self):
                url = urlsplit(self.path)
                request.args = Args(parse_qsl(url.query))
                request.sent = self.rfile.read(int(self.headers.get("content-length", 0)))
                x, status = {"error": "nothing here"}, 404
                parts = url.path.split("/")
                for how, path, f in routes:
                    if how == self.command and len(path) == len(parts) and all(p[:1] == "<" or p == q for p, q in zip(path, parts)):
                        x, status = None, 200
                        ins = {p[1:-1].split(":")[-1]: int(q) if p.startswith("<int:") else unquote(q) for p, q in zip(path, parts) if p[:1] == "<"}
                        try:
                            x = f(**ins)
                            if isinstance(x, tuple):
                                x, status = x
                        except Stop as e:
                            status, x = e.args
                self.send_response(status)
                self.end_headers()
                self.wfile.write((x if isinstance(x, str) else json.dumps(x)).encode())
            do_GET = do_POST = go
        ThreadingHTTPServer(("127.0.0.1", port), Answer).serve_forever()
