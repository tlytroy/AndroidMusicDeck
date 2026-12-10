import ctypes, ctypes.wintypes as w, sys, time
try: ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception: pass
u = ctypes.windll.user32
hs = []
@ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)
def cb(h, lp):
    if u.IsWindowVisible(h):
        n = ctypes.create_unicode_buffer(64); u.GetWindowTextW(h, n, 64)
        if n.value.strip() == 'AndroidMusicDeck': hs.append(h)
    return True
u.EnumWindows(cb, 0)
h = hs[-1]
r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
# 齿轮在右上角：右边缘 -16px, 顶部 +14px（按 1.75 缩放算）
x = r.right - int(sys.argv[1] if len(sys.argv) > 1 else 30)
y = r.top + int(sys.argv[2] if len(sys.argv) > 2 else 26)
u.SetForegroundWindow(h); time.sleep(0.4)
ctypes.windll.user32.SetCursorPos(x, y); time.sleep(0.2)
for down, up in ((0x0002, 0x0004),):
    u.mouse_event(down, 0, 0, 0, 0); time.sleep(0.08); u.mouse_event(up, 0, 0, 0, 0)
time.sleep(1.2)
print('clicked', x, y)
