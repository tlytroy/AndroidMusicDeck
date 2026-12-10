import subprocess, time, os, ctypes, ctypes.wintypes as w
EXE = r'target\x86_64-pc-windows-gnu\debug\androidmusicdeck.exe'
os.system('taskkill /F /IM androidmusicdeck.exe >nul 2>&1'); time.sleep(1)
subprocess.Popen([EXE], creationflags=0x8, stdout=open('.tmp-run.log','w'), stderr=subprocess.STDOUT)
time.sleep(7)

u = ctypes.windll.user32
def wins():
    hs = []
    E = ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)
    def cb(h, l):
        n = ctypes.create_unicode_buffer(512); u.GetWindowTextW(h, n, 512)
        if n.value.strip() == 'AndroidMusicDeck': hs.append(h)
        return True
    u.EnumWindows(E(cb), 0); return hs

h1 = wins()
print('1) 启动后窗口数:', len(h1))
ini = os.path.join(os.path.dirname(EXE), 'config.ini')
print('2) config.ini 存在:', os.path.exists(ini))
if os.path.exists(ini):
    print('   前 3 行:', open(ini, encoding='utf-8').read().splitlines()[:3])

# 第二个实例应自己退出
t0 = time.time()
p2 = subprocess.Popen([EXE], creationflags=0x8, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
try:
    out2 = p2.communicate(timeout=12)[0].decode('utf-8', 'ignore')
    print(f'3) 第二实例退出: 是, 用时 {time.time()-t0:.1f}s')
    print('   它的日志尾:', [l for l in out2.strip().splitlines() if '实例' in l][:1])
except subprocess.TimeoutExpired:
    p2.kill(); print('3) 第二实例退出: 否（仍在前台）')
print('4) 之后窗口数:', len(wins()))

# X 按钮 → 应收进托盘（隐藏）
u.PostMessageW(h1[0], 0x0010, 0, 0)   # WM_CLOSE
time.sleep(1.5)
print('5) 点 X 之后窗口可见:', bool(u.IsWindowVisible(h1[0])))
print('6) 进程还活着:', bool(u.IsWindow(h1[0])))

# 再启动一个实例 → 应把窗口唤回来
subprocess.Popen([EXE], creationflags=0x8, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(4)
print('7) 再启动一次后窗口可见:', bool(u.IsWindowVisible(h1[0])))
