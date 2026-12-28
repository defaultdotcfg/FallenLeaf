# servir.py PASTA [pasta do jogo, saida.nro]: only this computer sees it. the last two are for trying the page w/o hands
import http.server,functools,sys,shutil
class H(http.server.SimpleHTTPRequestHandler):
    extensions_map={**http.server.SimpleHTTPRequestHandler.extensions_map,'.js':'text/javascript','.wasm':'application/wasm','.gz':'application/octet-stream'}
    def log_message(self,*a): pass
    def end_headers(self): self.send_header('Cache-Control','no-store'); super().end_headers()
    def translate_path(self,p): return sys.argv[2]+'/'+{'/teste.cia':'update.cia','/teste.cci':'game.cci'}[p] if p in('/teste.cia','/teste.cci') and len(sys.argv)>3 else super().translate_path(p)
    def do_PUT(self):
        if self.path!='/saida.nro' or len(sys.argv)<4: return self.send_error(403)
        n=int(self.headers['Content-Length'])
        with open(sys.argv[3],'wb') as f:
            while n: b=self.rfile.read(min(n,1<<20)); f.write(b); n-=len(b)
        self.send_response(200); self.send_header('Content-Length','0'); self.end_headers()
http.server.ThreadingHTTPServer(('127.0.0.1',8932),functools.partial(H,directory=sys.argv[1])).serve_forever()
