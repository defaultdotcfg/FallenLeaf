# the window: montar.sh OUT.exe [/define:TESTE], w/ the compiler every Windows has
cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; python -X utf8 textos.py
/c/Windows/Microsoft.NET/Framework64/v4.0.30319/csc.exe /nologo /utf8output /codepage:65001 /optimize /target:winexe /platform:x64 /win32icon:folha.ico /win32manifest:app.manifest /resource:folha.png,folha.png /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Core.dll /r:System.IO.Compression.dll /r:System.IO.Compression.FileSystem.dll $2 "/out:$1" Janela.cs Atualiza.cs Obra.cs Textos.cs
