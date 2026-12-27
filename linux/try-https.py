"""Two HTTPS servers on this computer for the tests in src/cloud/http/secure/. `try-https.sh` runs it."""

import http.server
import ssl
import sys
import threading
import time

still_open = 0


class Answers(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def say(self, status, text, **headers):
        self.send_response(status)
        for name, value in headers.items():
            self.send_header(name, value)
        self.send_header("Content-Length", str(len(text)))
        self.end_headers()
        self.wfile.write(text)

    def piece(self, text):
        self.wfile.write(b"%x\r\n%s\r\n" % (len(text), text))
        self.wfile.flush()

    def pieces(self, count, wait):
        self.send_response(200)
        self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()
        for _ in range(count):
            self.piece(b"data: x\n\n")
            time.sleep(wait)
        self.wfile.write(b"0\r\n\r\n")

    def do_POST(self):
        global still_open
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        what = self.path.rsplit("/", 1)[1]
        if what == "echo":
            self.say(200, self.headers["Authorization"].encode() + b" " + body)
        elif what == "slowly":
            self.pieces(8, 0.05)
        elif what == "refused":
            self.say(401, b"wrong key")
        elif what == "moved":
            self.say(302, b"", Location="/v1/echo")
        elif what == "open":
            self.say(200, str(still_open).encode())
        elif what == "endless":
            still_open += 1
            try:
                self.pieces(1_000, 0.05)
            except OSError:
                self.close_connection = True
            finally:
                still_open -= 1


for port, certificate, key in zip(sys.argv[1::3], sys.argv[2::3], sys.argv[3::3]):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", int(port)), Answers)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(certificate, key)
    server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever).start()
