import React from "react";
import { invoke } from "@tauri-apps/api/core";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles/app.css";

// 让窗口底色透明，圆角外的部分才会露出桌面
document.body.classList.add("transparent");

// 这个窗口没有 devtools，JS 异常必须转发到 Rust 的 stderr，否则完全是黑盒
const report = (m: string) => {
  invoke("client_error", { msg: m }).catch(() => {});
};
setTimeout(() => report("boot ok"), 300);
window.addEventListener("error", (e) => report(`error: ${e.message}`));
window.addEventListener("unhandledrejection", (e) =>
  report(`reject: ${String((e as PromiseRejectionEvent).reason)}`)
);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
