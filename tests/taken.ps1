# taken.ps1 <program> <address, hex> [arguments]: the program started with
# 64 KB at that address taken before anything of it runs, as Windows or an
# overlay may have it (0.0.30 crashed so: Game.dll must be at 6F000000).
param([string]$exe, [string]$at, [string]$rest = "")
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class T {
  [StructLayout(LayoutKind.Sequential)] public struct SI { public int cb; public IntPtr a, b, c; public int x, y, w, h, cx, cy, f, flags; public short show, r2; public IntPtr r, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] public struct PI { public IntPtr p, t; public int pid, tid; }
  [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool CreateProcessW(string n, StringBuilder l, IntPtr a, IntPtr b, bool inh, int f, IntPtr e, string d, ref SI s, out PI p);
  [DllImport("kernel32")] static extern IntPtr VirtualAllocEx(IntPtr p, IntPtr at, IntPtr n, int t, int prot);
  [DllImport("kernel32")] static extern int ResumeThread(IntPtr t);
  [DllImport("kernel32")] static extern int WaitForSingleObject(IntPtr h, int ms);
  [DllImport("kernel32")] static extern bool GetExitCodeProcess(IntPtr h, out int c);
  [DllImport("kernel32")] static extern IntPtr GetStdHandle(int n);
  public static int Run(string exe, long at, string rest) {
    var s = new SI(); s.cb = Marshal.SizeOf(s); s.flags = 0x100; s.i = GetStdHandle(-10); s.o = GetStdHandle(-11); s.e = GetStdHandle(-12); PI p;
    if (!CreateProcessW(exe, new StringBuilder("\"" + exe + "\" " + rest), IntPtr.Zero, IntPtr.Zero, true, 4, IntPtr.Zero, null, ref s, out p)) return -1;
    IntPtr got = VirtualAllocEx(p.p, (IntPtr)at, (IntPtr)0x10000, 0x3000, 4);
    Console.WriteLine("taken at " + got.ToInt64().ToString("X") + " in " + p.pid);
    ResumeThread(p.t); WaitForSingleObject(p.p, -1); int c; GetExitCodeProcess(p.p, out c); return c;
  }
}
"@
exit [T]::Run($exe, [Convert]::ToInt64($at, 16), $rest)
