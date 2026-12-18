package com.deck;

import java.io.OutputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Collection;
import java.util.List;

/**
 * AndroidMusicDeck · ADB 桥接探针
 *
 * 为什么需要它：dumpsys 只打印 MediaMetadata 的 description 字段，
 * 拿不到总时长和封面。这里在 shell UID（uid=2000）下用 app_process
 * 直接读 MediaSession，回答两件事：
 *   1. METADATA_KEY_DURATION —— 做真进度条
 *   2. ALBUM_ART —— 显示真封面
 *   3. --like —— 调用当前播放器的「喜欢」自定义动作（目前已知网易云：
 *      name=like / action=com.netease.cloudmusic.STAR）
 *
 * 不依赖 android.jar（全部反射），手机侧不装任何 APK。
 * dex 推到 /data/local/tmp，跑完删除。
 *
 * 用法：
 *   CLASSPATH=/data/local/tmp/deckbridge.dex app_process /system/bin com.deck.Bridge
 *   ... com.deck.Bridge --json
 *   ... com.deck.Bridge --json --art /data/local/tmp/deckart.png
 */
public class Bridge {

    static final String TAG = "[bridge]";

    static final String K_TITLE = "android.media.metadata.TITLE";
    static final String K_ARTIST = "android.media.metadata.ARTIST";
    static final String K_ALBUM = "android.media.metadata.ALBUM";
    static final String K_DURATION = "android.media.metadata.DURATION";
    static final String K_ART = "android.media.metadata.ALBUM_ART";
    static final String K_ART_URI = "android.media.metadata.ALBUM_ART_URI";

    static boolean json = false;
    static String artPath = null;
    static boolean like = false;
    static long seekMs = -1;

    public static void main(String[] args) {
        for (int i = 0; i < args.length; i++) {
            if ("--json".equals(args[i])) json = true;
            else if ("--like".equals(args[i])) { json = true; like = true; }
            else if ("--seek".equals(args[i]) && i + 1 < args.length) {
                json = true;
                seekMs = Long.parseLong(args[++i]);
            }
            else if ("--art".equals(args[i]) && i + 1 < args.length) artPath = args[++i];
        }
        try {
            if (seekMs >= 0) runSeek(seekMs);
            else if (like) runLike();
            else run();
        } catch (Throwable t) {
            if (json) System.out.println("{\"error\":\"" + esc(String.valueOf(root(t))) + "\"}");
            else { System.out.println(TAG + " FATAL " + t); t.printStackTrace(System.out); }
        }
    }

    static void run() {
        Object mgr = sessionManager();
        if (mgr == null) { fail("no ISessionManager"); return; }
        Method getSessions = find(mgr.getClass(), "getSessions");
        if (getSessions == null) { fail("no getSessions"); return; }

        Class<?>[] pt = getSessions.getParameterTypes();
        Object[] argv = new Object[pt.length];
        for (int k = 0; k < pt.length; k++) argv[k] = (pt[k] == int.class) ? Integer.valueOf(0) : null;

        List<?> sessions;
        try {
            sessions = (List<?>) getSessions.invoke(mgr, argv);
        } catch (Throwable t) { fail("getSessions: " + root(t)); return; }
        if (sessions == null) { fail("sessions=null"); return; }

        if (!json) System.out.println(TAG + " uid=" + uid() + " api=" + api() + " sessions=" + sessions.size());

        boolean any = false;
        for (Object token : sessions) {
            Object ctrl = call(token, "getBinder", new Class<?>[]{});
            if (ctrl == null) continue;
            String pkg = (String) call(ctrl, "getPackageName", new Class<?>[]{});
            Object md = call(ctrl, "getMetadata", new Class<?>[]{});
            if (md == null) continue;

            String title = (String) call(md, "getString", new Class<?>[]{String.class}, K_TITLE);
            String artist = (String) call(md, "getString", new Class<?>[]{String.class}, K_ARTIST);
            String album = (String) call(md, "getString", new Class<?>[]{String.class}, K_ALBUM);
            Object durO = call(md, "getLong", new Class<?>[]{String.class}, K_DURATION);
            long dur = (durO instanceof Long) ? (Long) durO : 0L;
            Boolean liked = null;
            Object rating = call(md, "getRating", new Class<?>[]{String.class},
                    "android.media.metadata.USER_RATING");
            if (rating != null) {
                Object h = call(rating, "hasHeart", new Class<?>[]{});
                if (h instanceof Boolean) liked = (Boolean) h;
            }

            Object st = call(ctrl, "getPlaybackState", new Class<?>[]{});
            int state = -1;
            long pos = -1;
            if (st != null) {
                Object s = call(st, "getState", new Class<?>[]{});
                Object p = call(st, "getPosition", new Class<?>[]{});
                if (s instanceof Integer) state = (Integer) s;
                if (p instanceof Long) pos = (Long) p;
            }

            Object art = call(md, "getBitmap", new Class<?>[]{String.class}, K_ART);
            int aw = 0, ah = 0;
            String artFile = null;
            if (art != null) {
                Object w = call(art, "getWidth", new Class<?>[]{});
                Object h = call(art, "getHeight", new Class<?>[]{});
                if (w instanceof Integer) aw = (Integer) w;
                if (h instanceof Integer) ah = (Integer) h;
                if (artPath != null) artFile = savePng(art, artPath);
            }

            if (json) {
                System.out.println("{\"pkg\":\"" + esc(pkg) + "\",\"title\":\"" + esc(title)
                        + "\",\"artist\":\"" + esc(artist) + "\",\"album\":\"" + esc(album)
                        + "\",\"duration\":" + dur + ",\"position\":" + pos
                        + ",\"state\":" + state + ",\"artW\":" + aw + ",\"artH\":" + ah
                        + ",\"liked\":" + (liked == null ? "null" : liked.toString())
                        + ",\"artFile\":" + (artFile == null ? "null" : "\"" + esc(artFile) + "\"")
                        + "}");
            } else {
                System.out.println(TAG + " pkg=" + pkg + " state=" + state + " pos=" + pos);
                System.out.println(TAG + " title=" + title + " / " + artist + " / " + album);
                System.out.println(TAG + " duration=" + dur + " art=" + aw + "x" + ah + " file=" + artFile);
                Object keys = call(md, "keySet", new Class<?>[]{});
                System.out.println(TAG + " keys=" + keys);
                System.out.println(TAG + " artUri=" + call(md, "getString", new Class<?>[]{String.class}, K_ART_URI));
            }
            any = true;
        }
        if (!any) fail("no session with metadata");
    }

    /**
     * 点一下「喜欢」。系统只提供 sendCustomAction(pkg, action, extras)，
     * 真正要发的是 CustomAction.getAction()，不是给人看的 display name。
     */
    static void runLike() {
        try {
            Object mgr = sessionManager();
            if (mgr == null) { fail("no ISessionManager"); return; }
            Method getSessions = find(mgr.getClass(), "getSessions");
            if (getSessions == null) { fail("no getSessions"); return; }
            Class<?>[] pt = getSessions.getParameterTypes();
            Object[] argv = new Object[pt.length];
            for (int k = 0; k < pt.length; k++) argv[k] = (pt[k] == int.class) ? Integer.valueOf(0) : null;
            List<?> sessions = (List<?>) getSessions.invoke(mgr, argv);
            if (sessions == null) { fail("sessions=null"); return; }

            Object pick = null;
            String pickPkg = null;
            String pickAction = null;
            // 第一轮只看正在播的会话；找不到再放宽到任意带 like 动作的会话
            for (int pass = 0; pass < 2 && pick == null; pass++) {
                for (Object token : sessions) {
                    Object ctrl = call(token, "getBinder", new Class<?>[]{});
                    if (ctrl == null) continue;
                    Object st = call(ctrl, "getPlaybackState", new Class<?>[]{});
                    if (st == null) continue;
                    int state = -1;
                    Object s = call(st, "getState", new Class<?>[]{});
                    if (s instanceof Integer) state = (Integer) s;
                    if (pass == 0 && state != 3 && state != 6) continue;
                    Object acts = call(st, "getCustomActions", new Class<?>[]{});
                    if (!(acts instanceof List)) continue;
                    for (Object a : (List<?>) acts) {
                        if (!isLikeAction(a)) continue;
                        pick = ctrl;
                        pickAction = (String) call(a, "getAction", new Class<?>[]{});
                        pickPkg = (String) call(ctrl, "getPackageName", new Class<?>[]{});
                        break;
                    }
                    if (pick != null) break;
                }
            }
            if (pick == null) { fail("no like action"); return; }
            sendCustomAction(pick, pickPkg, pickAction);
            System.out.println("{\"ok\":true,\"pkg\":\"" + esc(pickPkg)
                    + "\",\"action\":\"" + esc(pickAction) + "\"}");
        } catch (Throwable t) {
            if (json) System.out.println("{\"error\":\"" + esc("like: " + String.valueOf(root(t))) + "\"}");
            else System.out.println(TAG + " like failed: " + root(t));
        }
    }

    static long[] playback(Object ctrl) {
        long state = -1, pos = -1, updated = -1, speed = 1000;
        Object st = call(ctrl, "getPlaybackState", new Class<?>[]{});
        if (st == null) return new long[]{state, pos, updated, speed};
        Object s = call(st, "getState", new Class<?>[]{});
        Object p = call(st, "getPosition", new Class<?>[]{});
        Object u = call(st, "getLastPositionUpdateTime", new Class<?>[]{});
        Object v = call(st, "getSpeed", new Class<?>[]{});
        if (s instanceof Integer) state = (Integer) s;
        if (p instanceof Long) pos = (Long) p;
        if (u instanceof Long) updated = (Long) u;
        if (v instanceof Float) speed = Math.round(((Float) v) * 1000.0f);
        return new long[]{state, pos, updated, speed};
    }

    static long nowElapsed() {
        try {
            Object n = Class.forName("android.os.SystemClock")
                    .getMethod("elapsedRealtime").invoke(null);
            if (n instanceof Long) return (Long) n;
        } catch (Throwable ignore) { }
        return -1;
    }

    static long currentPos(long[] ps) {
        if (ps[1] < 0) return -1;
        long now = nowElapsed();
        if (now < 0 || ps[2] < 0 || !(ps[0] == 3 || ps[0] == 6)) return ps[1];
        long delta = Math.max(0L, now - ps[2]);
        return ps[1] + (delta * ps[3]) / 1000L;
    }

    /**
     * 实验：通过 ISessionController.seekTo(long) 让当前活跃播放器跳转。
     * 只挑正在播放/缓冲/暂停的会话，优先网易云。
     */
    static void runSeek(long target) {
        try {
            Object mgr = sessionManager();
            if (mgr == null) { System.out.println("{\"ok\":false,\"error\":\"no ISessionManager\"}"); return; }
            Method getSessions = find(mgr.getClass(), "getSessions");
            if (getSessions == null) { System.out.println("{\"ok\":false,\"error\":\"no getSessions\"}"); return; }
            Class<?>[] pt = getSessions.getParameterTypes();
            Object[] argv = new Object[pt.length];
            for (int k = 0; k < pt.length; k++) argv[k] = (pt[k] == int.class) ? Integer.valueOf(0) : null;
            List<?> sessions = (List<?>) getSessions.invoke(mgr, argv);
            if (sessions == null) { System.out.println("{\"ok\":false,\"error\":\"sessions=null\"}"); return; }

            Object pick = null;
            String pickPkg = null;
            int bestRank = 99;
            for (Object token : sessions) {
                Object ctrl = call(token, "getBinder", new Class<?>[]{});
                if (ctrl == null) continue;
                String pkg = (String) call(ctrl, "getPackageName", new Class<?>[]{});
                long[] ps = playback(ctrl);
                int rank;
                if ((ps[0] == 3 || ps[0] == 6) && "com.netease.cloudmusic".equals(pkg)) rank = 0;
                else if (ps[0] == 3 || ps[0] == 6) rank = 1;
                else if (ps[0] == 2) rank = 2;
                else continue;
                if (rank < bestRank) { bestRank = rank; pick = ctrl; pickPkg = pkg; }
            }
            if (pick == null) {
                System.out.println("{\"ok\":false,\"error\":\"no active session to seek\"}");
                return;
            }

            long[] before = playback(pick);
            long beforeNow = currentPos(before);
            Method seek = null;
            boolean withPkg = false;
            StringBuilder names = new StringBuilder();
            for (Method m : pick.getClass().getMethods()) {
                if (m.getName().toLowerCase().contains("seek")) {
                    if (names.length() > 0) names.append(",");
                    names.append(m.getName()).append("(");
                    Class<?>[] mp = m.getParameterTypes();
                    for (int i = 0; i < mp.length; i++) names.append(i > 0 ? "," : "").append(mp[i].getSimpleName());
                    names.append(")");
                }
                if (m.getName().equals("seekTo") && m.getParameterTypes().length == 1
                        && m.getParameterTypes()[0] == long.class) seek = m;
                if (m.getName().equals("seekTo") && m.getParameterTypes().length == 2
                        && m.getParameterTypes()[0] == String.class
                        && m.getParameterTypes()[1] == long.class) {
                    seek = m;
                    withPkg = true;
                }
            }
            if (seek == null) {
                System.out.println("{\"ok\":false,\"pkg\":\"" + esc(pickPkg)
                        + "\",\"error\":\"no seekTo(long)\",\"methods\":\"" + esc(names.toString())
                        + "\",\"class\":\"" + esc(pick.getClass().getName()) + "\"}");
                return;
            }
            seek.setAccessible(true);
            if (withPkg) seek.invoke(pick, pickPkg, Long.valueOf(target));
            else seek.invoke(pick, Long.valueOf(target));
            Thread.sleep(850);
            long[] after = playback(pick);
            System.out.println("{\"ok\":true,\"pkg\":\"" + esc(pickPkg)
                    + "\",\"class\":\"" + esc(pick.getClass().getName())
                    + "\",\"method\":\"" + esc(withPkg ? "seekTo(String,long)" : "seekTo(long)")
                    + "\",\"target\":" + target
                    + ",\"beforeState\":" + before[0] + ",\"beforeRaw\":" + before[1]
                    + ",\"beforeNow\":" + beforeNow
                    + ",\"afterState\":" + after[0] + ",\"afterRaw\":" + after[1]
                    + ",\"afterNow\":" + currentPos(after)
                    + ",\"afterUpdated\":" + after[2] + "}");
        } catch (Throwable t) {
            System.out.println("{\"ok\":false,\"target\":" + target
                    + ",\"error\":\"" + esc(root(t).getClass().getSimpleName() + ": " + root(t).getMessage()) + "\"}");
        }
    }

    static boolean isLikeAction(Object a) {
        String name = (String) call(a, "getName", new Class<?>[]{});
        String action = (String) call(a, "getAction", new Class<?>[]{});
        if (action == null || action.isEmpty()) return false;
        String lower = action.toLowerCase();
        if (lower.equals("com.netease.cloudmusic.star")) return true;
        if (name == null) return false;
        String n = name.trim().toLowerCase();
        return n.equals("like") || n.equals("heart") || n.equals("喜欢") || n.contains("喜欢");
    }

    static void sendCustomAction(Object ctrl, String pkg, String action) throws Throwable {
        Throwable last = null;
        for (Method m : ctrl.getClass().getMethods()) {
            if (!m.getName().equals("sendCustomAction")) continue;
            Class<?>[] ps = m.getParameterTypes();
            if (ps.length != 3) continue;
            try {
                m.setAccessible(true);
                m.invoke(ctrl, pkg, action, null);
                return;
            } catch (Throwable t) {
                last = t;
            }
        }
        throw new RuntimeException(last == null ? "no sendCustomAction method" : String.valueOf(root(last)));
    }

    static void fail(String why) {
        if (json) System.out.println("{\"error\":\"" + esc(why) + "\"}");
        else System.out.println(TAG + " " + why);
    }

    /** 把 MediaMetadata 里的 Bitmap 存成 PNG（反射调 compress） */
    static String savePng(Object bitmap, String path) {
        try {
            Class<?> fmt = Class.forName("android.graphics.Bitmap$CompressFormat");
            Object png = fmt.getMethod("valueOf", String.class).invoke(null, "PNG");
            OutputStream os = new java.io.FileOutputStream(path);
            Method compress = bitmap.getClass().getMethod("compress", fmt, int.class, OutputStream.class);
            compress.setAccessible(true);
            Object ok = compress.invoke(bitmap, png, Integer.valueOf(100), os);
            os.close();
            return Boolean.TRUE.equals(ok) ? path : null;
        } catch (Throwable t) {
            if (!json) System.out.println(TAG + " savePng failed: " + root(t));
            return null;
        }
    }

    // ---------- 反射工具 ----------

    static Object sessionManager() {
        try {
            Class<?> sm = Class.forName("android.os.ServiceManager");
            Object binder = sm.getMethod("getService", String.class).invoke(null, "media_session");
            if (binder == null) return null;
            Class<?> stub = Class.forName("android.media.session.ISessionManager$Stub");
            return stub.getMethod("asInterface", Class.forName("android.os.IBinder")).invoke(null, binder);
        } catch (Throwable t) {
            if (!json) System.out.println(TAG + " sessionManager failed: " + root(t));
            return null;
        }
    }

    static Method find(Class<?> c, String name) {
        for (Method m : c.getMethods()) if (m.getName().equals(name)) return m;
        return null;
    }

    static Object call(Object target, String name, Class<?>[] sig, Object... args) {
        try {
            Method m = target.getClass().getMethod(name, sig);
            m.setAccessible(true);
            return m.invoke(target, args);
        } catch (NoSuchMethodException e) {
            for (Method m : target.getClass().getMethods()) {
                if (m.getName().equals(name) && m.getParameterTypes().length == sig.length) {
                    try { m.setAccessible(true); return m.invoke(target, args); } catch (Throwable ignore) { }
                }
            }
            return null;
        } catch (Throwable t) {
            return null;
        }
    }

    static Throwable root(Throwable t) {
        while (t.getCause() != null) t = t.getCause();
        return t;
    }

    static String esc(String s) {
        if (s == null) return "";
        StringBuilder b = new StringBuilder(s.length() + 8);
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"': b.append("\\\""); break;
                case '\\': b.append("\\\\"); break;
                case '\n': b.append("\\n"); break;
                case '\r': b.append("\\r"); break;
                case '\t': b.append("\\t"); break;
                default:
                    if (c < 0x20) b.append(String.format("\\u%04x", (int) c));
                    else b.append(c);
            }
        }
        return b.toString();
    }

    static int uid() {
        try {
            java.io.BufferedReader r = new java.io.BufferedReader(new java.io.FileReader("/proc/self/status"));
            String line;
            while ((line = r.readLine()) != null) {
                if (line.startsWith("Uid:")) {
                    String[] parts = line.trim().split("\\s+");
                    if (parts.length > 1) { r.close(); return Integer.parseInt(parts[1]); }
                }
            }
            r.close();
        } catch (Throwable ignore) { }
        return -1;
    }

    static String api() {
        try {
            Field f = Class.forName("android.os.Build$VERSION").getField("SDK_INT");
            return String.valueOf(f.get(null));
        } catch (Throwable t) { return "?"; }
    }
}
