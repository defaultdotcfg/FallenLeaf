import http.server,os,sys
R=sys.argv[1]
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        b=open(R+'/v2/partes/'+os.path.basename(s.path),'rb').read()
        if os.path.exists(R+'/estraga') and s.path.endswith('port.zip'): b=b[:5000]+b'?'+b[5001:]
        s.send_response(200); s.send_header('Content-Length',str(len(b))); s.end_headers(); s.wfile.write(b); print(s.path,len(b),flush=True)
    def log_message(*a): pass
http.server.HTTPServer(('127.0.0.1',8944),H).serve_forever()
