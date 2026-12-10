import ctypes, ctypes.wintypes as w, subprocess, time, sys
from PIL import ImageGrab
import tkinter as tk

EXE = r'target\x86_64-pc-windows-gnu\debug\androidmusicdeck.exe'
TITLE = 'AndroidMusicDeck'

subprocess.Popen([EXE], creationflags=0x00000008,
                 stdout=open('.tmp-run.log','w'), stderr=subprocess.STDOUT)
time.sleep(7)

try: ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception: pass

root = tk.Tk()
root.overrideredirect(True)
root.geometry(f"{root.winfo_screenwidth()}x{root.winfo_screenheight()}+0+0")
root.configure(bg='#0b0a12')
root.attributes('-topmost', False)
root.lower()
root.update()
time.sleep(1.2)

u = ctypes.windll.user32
h = u.FindWindowW(None, TITLE)
if not h:
    print('window not found'); sys.exit(1)
u.SetWindowPos(h, -1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040)  # HWND_TOPMOST, NOMOVE|NOSIZE|SHOW
time.sleep(0.8)

r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
pad = 64
box = (r.left - pad, r.top - pad, r.right + pad, r.bottom + pad)
img = ImageGrab.grab(bbox=box, all_screens=True)
img.save('screenshots/hero.png')
ImageGrab.grab(bbox=(r.left, r.top, r.right, r.bottom), all_screens=True).save('screenshots/live.png')
print('hero', img.size, 'card', r.right - r.left, r.bottom - r.top)
root.destroy()
