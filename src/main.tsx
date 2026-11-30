import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { Desktop } from "./desktop/Desktop";
import "./styles.css";
// 같은 화면 코드를 여러 창이 씀: "main" = 런처, "desktop"·"desktop-1"… = 모니터별 바탕화면
const desktop = (() => { try { return getCurrentWindow().label.startsWith("desktop"); } catch { return false; } })();
if (desktop) document.documentElement.classList.add("desk");
createRoot(document.getElementById("root")!).render(desktop ? <Desktop /> : <App />);
