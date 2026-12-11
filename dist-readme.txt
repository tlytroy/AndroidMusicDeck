AndroidMusicDeck v0.5.0  (Windows x64 便携版)
============================================

在电脑上控制手机正在播放的音乐/音量，不需要在手机上装 App，
走 ADB 的媒体会话接口（Android 5.0+）。

用法
----
1. 解压到任意目录（不要在压缩包里直接运行）
2. 手机开「开发者选项 → 无线调试」，记下 IP:端口（或 USB 连一次 `adb tcpip 5555`）
3. 双击 androidmusicdeck.exe
4. 没自动连上时，点卡片右上角齿轮 → 手机地址填 192.168.x.x:端口 → 保存
   （点「发现」会列出当前 adb 能看到的设备）

目录内容
--------
androidmusicdeck.exe   主程序
WebView2Loader.dll     WebView2 加载器，必须和 exe 放在一起
adb\adb.exe            ADB 本体（随包附带，不依赖系统环境）
config.ini             首次运行自动生成，改地址/轮询间隔/置顶都在这
bridge\classes.dex     读「总时长 + 专辑封面」的桥接程序（可选，随包带）
config.ini.example     配置示例

常见问题
--------
* 显示"未连接"：手机无线调试关了？电脑和手机不在同一个 Wi-Fi？
  先手动跑一次 adb\adb.exe devices 看能不能列出设备
* 音量拉不动：部分机型把媒体音量交给 App 自己处理，ADB 改不了
* 托盘图标：关闭窗口 = 收进托盘，托盘菜单里可以退出
* 没有封面 / 没有进度条：`bridge\classes.dex` 没在 exe 同级目录，或手机侧被策略拦了。
  把 bridge 目录放回 exe 旁边重启即可；删掉它也能正常用，只是退回占位图标
* 进度条能不能拖：不能，ADB 没有 seek 命令（可拖动的是音量条）
