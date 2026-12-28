param($ProcId,$Out)
Add-Type -ReferencedAssemblies System.Drawing @'
using System;using System.Drawing;using System.Runtime.InteropServices;
public class F{[DllImport("user32.dll")]static extern bool SetProcessDPIAware();[DllImport("user32.dll")]static extern bool PrintWindow(IntPtr h,IntPtr d,uint f);[DllImport("user32.dll")]static extern bool GetWindowRect(IntPtr h,out R r);public struct R{public int a,b,c,d;}
public static void Go(IntPtr h,string o){SetProcessDPIAware();R r;GetWindowRect(h,out r);var b=new Bitmap(r.c-r.a,r.d-r.b);using(var g=Graphics.FromImage(b)){var d=g.GetHdc();PrintWindow(h,d,2);g.ReleaseHdc(d);}b.Save(o);}}
'@
[F]::Go((Get-Process -Id $ProcId).MainWindowHandle,$Out)
