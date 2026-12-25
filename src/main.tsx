import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { Desktop } from "./desktop/Desktop";
import { FloatDock } from "./desktop/DockApps";
import "./styles.css";
// 같은 화면 코드를 여러 창이 씀: "main" = 런처, "desktop"·"desktop-1"… = 모니터별 바탕화면, "dock" = 어디서나 나오는 독
const label = (() => { try { return getCurrentWindow().label; } catch { return "main"; } })();
const desktop = label.startsWith("desktop"), dock = label === "dock";
if (desktop || dock) document.documentElement.classList.add("desk");
createRoot(document.getElementById("root")!).render(dock ? <FloatDock /> : desktop ? <Desktop /> : <App />);
