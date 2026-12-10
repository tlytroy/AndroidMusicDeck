import ctypes, ctypes.wintypes as w, sys, time
from PIL import ImageGrab
try: ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception: pass
u = ctypes.windll.user32
hs = []
@ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)
def cb(h, lp):
    if u.IsWindowVisible(h):
        n = ctypes.create_unicode_buffer(64); u.GetWindowTextW(h, n, 64)
        if 'AndroidMusicDeck' in n.value: hs.append(h)
    return True
u.EnumWindows(cb, 0)
print('windows', len(hs))
h = hs[0]
u.SetWindowPos(h, -1, 100, 100, 0, 0, 0x0001 | 0x0040); time.sleep(0.4)
u.InvalidateRect(h, None, True); time.sleep(0.6)
r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
ImageGrab.grab(bbox=(r.left, r.top, r.right, r.bottom)).save(sys.argv[1] if len(sys.argv) > 1 else 'screenshots/live.png')
print('saved', r.left, r.top, r.right - r.left, r.bottom - r.top)
