param($R)
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes; Add-Type 'using System;using System.Runtime.InteropServices;public class U{[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr a,IntPtr b);}'; $A=[Windows.Automation.AutomationElement]
function Soma($d){ (Get-ChildItem $d -Recurse -File | Sort-Object FullName | %{ $_.FullName.Substring($d.Length)+' '+(Get-FileHash $_.FullName).Hash }) -join "`n" }
function Botao($p,$re){ for($i=0;$i -lt 40;$i++){ $p.Refresh(); if($p.HasExited){return $null}; if($p.MainWindowHandle -ne 0){ $w=$A::FromHandle($p.MainWindowHandle); $b=$w.FindAll('Descendants',[Windows.Automation.Condition]::TrueCondition)|?{$_.Current.Name -match $re}|select -First 1; if($b){return $b} }; Start-Sleep -Milliseconds 250 }; $null }
function Meu($d){ Get-Process FallenLeaf-Montador -EA 0 | ?{ $_.Path -like "$d*" } }
foreach($caso in 'preso','corrompido','certo'){
  $d="$R\d $caso é"; if(Test-Path $d){Remove-Item $d -Recurse -Force}; Copy-Item "$R\v1\FallenLeaf-Montador" $d -Recurse; $antes=Soma $d; $f=$null
  if($caso -eq 'corrompido'){ Set-Content "$R\estraga" 1 } else { Remove-Item "$R\estraga" -EA 0 }
  if($caso -eq 'preso'){ $f=[IO.File]::Open("$d\pecas\link.ld",'Open','Read','Read') }
  $p=Start-Process "$d\FallenLeaf-Montador.exe" -PassThru; $b=Botao $p '0\.2\.0'; "$caso | botao: $($b.Current.Name)"
  if($caso -eq 'preso'){ powershell -NoProfile -ExecutionPolicy Bypass -File "$R\foto.ps1" -ProcId $p.Id -Out "$R\u1.png" }
  [void][U]::PostMessage([IntPtr]$b.Current.NativeWindowHandle,0xF5,[IntPtr]0,[IntPtr]0)
  if($caso -ne 'certo'){ $e=Botao $p 'nada mudou|nothing changed'; "   aviso: $($e.Current.Name)"; if($caso -eq 'preso'){ powershell -NoProfile -ExecutionPolicy Bypass -File "$R\foto.ps1" -ProcId $p.Id -Out "$R\u2.png" }; Stop-Process -Id $p.Id; $p.WaitForExit(); if($f){$f.Close()}; $dep=Soma $d; $x=($dep -split "`n")|?{$_ -notmatch 'novas'}; "   igual a antes: $(($x -join "`n") -eq $antes)" }
  else { $p.WaitForExit(15000)|Out-Null; Start-Sleep 3; $n=Meu $d; "   antigo fechou: $($p.HasExited); novo aberto: $([bool]$n), titulo '$($n.MainWindowTitle)'"; $n|Stop-Process; Start-Sleep 1; "   igual ao pacote novo: $((Soma $d) -eq (Soma "$R\v2\FallenLeaf-Montador")); sobras: $((Get-ChildItem $d -Recurse|?{$_.Name -match 'velho|novas'}).Count)" }
}
