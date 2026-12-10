import ctypes, ctypes.wintypes as w, time, sys
try: ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception: pass
u = ctypes.windll.user32

def find():
    out = []
    @ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)
    def cb(h, lp):
        c = ctypes.create_unicode_buffer(64); u.GetClassNameW(h, c, 64)
        n = ctypes.create_unicode_buffer(64); u.GetWindowTextW(h, n, 64)
        if c.value == 'Tauri Window' and n.value.strip() == 'AndroidMusicDeck':
            out.append(h)
        return True
    u.EnumWindows(cb, 0)
    return out

def rect(h):
    r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r)); return r

def click(h, dx, dy):
    r = rect(h)
    u.SetForegroundWindow(h); time.sleep(0.3)
    u.SetCursorPos(r.left + dx, r.top + dy); time.sleep(0.15)
    u.mouse_event(0x0002, 0, 0, 0, 0); time.sleep(0.08); u.mouse_event(0x0004, 0, 0, 0, 0)
    time.sleep(1.0)

def shot(path):
    from PIL import ImageGrab
    h = find()[0]
    u.MoveWindow(h, 240, 200, 742, 259, True); time.sleep(0.4)
    u.InvalidateRect(h, None, True); time.sleep(0.7)
    r = rect(h)
    ImageGrab.grab(bbox=(r.left, r.top, r.right, r.bottom)).save(path)
    print('shot', path, r.left, r.top, r.right - r.left, r.bottom - r.top)

cmd = sys.argv[1]
if cmd == 'shot':
    shot(sys.argv[2])
elif cmd == 'gear':
    h = find()[0]
    u.ShowWindow(h, 9)
    u.MoveWindow(h, 240, 200, 742, 259, True)
    time.sleep(0.6)
    print('moved', rect(h).left, rect(h).top)
    click(h, 742 - 38, 34)
    shot(sys.argv[2])
