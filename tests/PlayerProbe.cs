// Support for compare-vlc.ps1. Run each player on the same non-interactive
// Windows desktop. Never enumerate, resize or close the user's own windows.
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public sealed class PlayerProbe : IDisposable
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct Startup
    {
        public int size;
        public string reserved, desktop, title;
        public int x, y, w, h, cols, rows, attr, flags;
        public short show, count;
        public IntPtr bytes, input, output, error;
    }
    [StructLayout(LayoutKind.Sequential)]
    private struct Handles { public IntPtr process, thread; public int pid, tid; }
    [StructLayout(LayoutKind.Sequential)]
    private struct Box { public int left, top, right, bottom; }
    private delegate bool Visitor(IntPtr hwnd, IntPtr context);

    [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr CreateDesktop(string name, string device, IntPtr mode,
        uint flags, uint access, IntPtr attributes);
    [DllImport("user32")] private static extern bool CloseDesktop(IntPtr desktop);
    [DllImport("user32")] private static extern bool EnumDesktopWindows(IntPtr desktop, Visitor visit, IntPtr context);
    [DllImport("user32")] private static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out int pid);
    [DllImport("user32")] private static extern bool GetWindowRect(IntPtr hwnd, out Box box);
    [DllImport("user32", CharSet = CharSet.Unicode)]
    private static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int length);
    [DllImport("user32", CharSet = CharSet.Unicode)]
    private static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint msg, IntPtr w, IntPtr l,
        uint flags, uint timeout, out IntPtr result);
    [DllImport("user32")] private static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32")] private static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int w, int h, int flags);
    [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool CreateProcess(string exe, StringBuilder cmd, IntPtr ps, IntPtr ts,
        bool inherit, uint flags, IntPtr env, string cwd, ref Startup startup, out Handles handles);
    [DllImport("kernel32")] private static extern bool CloseHandle(IntPtr handle);

    private readonly string name = "BettererPlayer-test-" + Guid.NewGuid().ToString("N");
    private IntPtr desktop, window, process;
    [DllImport("kernel32", SetLastError = true)]
    private static extern bool GetExitCodeProcess(IntPtr process, out uint code);
    private uint ExitCode()
    {
        if (!GetExitCodeProcess(process, out uint code)) throw new Win32Exception();
        return code;
    }
    [DllImport("kernel32", SetLastError = true)]
    private static extern bool QueryProcessCycleTime(IntPtr process, out ulong value);
    public ulong Cycles()
    {
        if (!QueryProcessCycleTime(process, out ulong value)) throw new Win32Exception();
        return value;
    }
    public Process Child { get; private set; }

    public PlayerProbe()
    {
        desktop = CreateDesktop(name, null, IntPtr.Zero, 0, 0xc7, IntPtr.Zero);
        if (desktop == IntPtr.Zero) throw new Win32Exception();
    }

    private bool Ready(string title)
    {
        EnumDesktopWindows(desktop, (hwnd, _) => {
            GetWindowThreadProcessId(hwnd, out int pid);
            if (pid != Child.Id || !IsWindowVisible(hwnd) || !GetWindowRect(hwnd, out Box r)
                || r.right - r.left < 300 || r.bottom - r.top < 150) return true;
            var caption = new StringBuilder(512);
            GetWindowText(hwnd, caption, caption.Capacity);
            if (caption.ToString().IndexOf(title, StringComparison.OrdinalIgnoreCase) < 0) return true;
            if (SendMessageTimeout(hwnd, 0, IntPtr.Zero, IntPtr.Zero, 2, 50, out IntPtr reply) == IntPtr.Zero)
                return true;
            window = hwnd;
            return false;
        }, IntPtr.Zero);
        return window != IntPtr.Zero;
    }

    // Excludes PowerShell startup and command assembly. Both programs must
    // show a main window and handle WM_NULL. This is not a first-frame timer.
    public double Start(string exe, string arguments, string title)
    {
        if (Child != null || desktop == IntPtr.Zero) throw new InvalidOperationException();
        var si = new Startup { size = Marshal.SizeOf<Startup>(), desktop = name };
        var line = new StringBuilder("\"" + exe + "\" " + arguments);
        var directory = Path.GetDirectoryName(exe);
        var timer = Stopwatch.StartNew();
        if (!CreateProcess(exe, line, IntPtr.Zero, IntPtr.Zero, false, 0x08000000,
            IntPtr.Zero, directory, ref si, out Handles handles)) throw new Win32Exception();
        CloseHandle(handles.thread);
        process = handles.process;
        try { Child = Process.GetProcessById(handles.pid); }
        catch { CloseHandle(process); process = IntPtr.Zero; throw; }
        while (!Ready(title))
        {
            if (Child.HasExited) throw new Exception("Player exited during launch, code " + ExitCode());
            if (timer.Elapsed.TotalSeconds > 20) throw new TimeoutException("Main window did not respond");
            Thread.Sleep(1);
        }
        double elapsed = timer.Elapsed.TotalMilliseconds;
        if (!SetWindowPos(window, IntPtr.Zero, 20, 20, 1280, 720, 0x14))
            throw new Exception("Cannot size the test window");
        return elapsed;
    }

    public void CheckWindow(string clip)
    {
        if (Child.HasExited || !GetWindowRect(window, out Box r) ||
            r.right - r.left != 1280 || r.bottom - r.top != 720)
            throw new Exception("Playback window closed or changed size");
        var caption = new StringBuilder(512);
        GetWindowText(window, caption, caption.Capacity);
        if (clip.Length != 0 && caption.ToString().IndexOf(clip, StringComparison.OrdinalIgnoreCase) < 0)
            throw new Exception("The player did not select the test video");
        if (SendMessageTimeout(window, 0, IntPtr.Zero, IntPtr.Zero, 2, 500, out IntPtr reply) == IntPtr.Zero)
            throw new Exception("The test window stopped responding");
    }

    public void Stop()
    {
        if (Child == null) return;
        try
        {
            if (!Child.HasExited && window != IntPtr.Zero)
                PostMessage(window, 0x10, IntPtr.Zero, IntPtr.Zero);
            if (!Child.HasExited && (window == IntPtr.Zero || !Child.WaitForExit(4000)))
            {
                Child.Kill();
                Child.WaitForExit();
                if (window != IntPtr.Zero) throw new Exception("Test player did not close normally");
                return;
            }
            if (ExitCode() != 0) throw new Exception("Player exit code " + ExitCode());
        }
        finally
        {
            CloseHandle(process);
            process = IntPtr.Zero;
            Child.Dispose();
            Child = null;
            window = IntPtr.Zero;
        }
    }

    public void Dispose()
    {
        try { Stop(); }
        finally
        {
            if (desktop != IntPtr.Zero) CloseDesktop(desktop);
            desktop = IntPtr.Zero;
        }
    }
}
