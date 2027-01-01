using System;
using System.Runtime.InteropServices;
public static class NativeCursor {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr wp, IntPtr lp);
    [DllImport("user32.dll", EntryPoint="SystemParametersInfoW")] public static extern bool Reload(uint action, uint param, IntPtr data, uint flags);
    [DllImport("Magnification.dll")] public static extern bool MagInitialize();
    [DllImport("Magnification.dll")] public static extern bool MagShowSystemCursor(bool show);
    [DllImport("Magnification.dll")] public static extern bool MagUninitialize();
    public static bool Restore() {
        bool initialized=MagInitialize();
        bool shown=initialized && MagShowSystemCursor(true);
        if(initialized) MagUninitialize();
        return Reload(0x0057,0,IntPtr.Zero,0) && shown;
    }
}
