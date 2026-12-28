# the releases as GitHub tells them, w/ R/v2/FallenLeaf.zip as the newest: test-server.py R
import http.server,hashlib,json,os,sys
R=sys.argv[1]
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        b=open(R+'/v2/FallenLeaf.zip','rb').read()
        if s.path=='/latest': b=json.dumps({'tag_name':'v0.2','assets':[{'name':'FallenLeaf.zip','size':len(b),'digest':'sha256:'+hashlib.sha256(b).hexdigest(),'browser_download_url':'http://127.0.0.1:8944/FallenLeaf.zip'}]}).encode()
        elif os.path.exists(R+'/estraga'): b=b[:5000]+bytes([b[5000]^1])+b[5001:]
        s.send_response(200); s.send_header('Content-Length',str(len(b))); s.end_headers(); s.wfile.write(b); print(s.path,len(b),flush=True)
    def log_message(*a): pass
http.server.HTTPServer(('127.0.0.1',8944),H).serve_forever()
