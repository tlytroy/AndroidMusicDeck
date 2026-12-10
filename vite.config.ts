import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri 期望固定端口；清屏交给 Rust 那侧
export default defineConfig({
  // Tauri 的 asset 协议按相对路径取文件；用默认的 "/" 会在 webview 里 404，
  // 表现就是"窗口出来了但里面一片空"。
  base: "./",
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
  },
  build: {
    target: "chrome105",
    minify: "esbuild",
    sourcemap: false,
  },
});
