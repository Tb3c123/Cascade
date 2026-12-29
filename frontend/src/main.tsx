import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./fonts/fonts.css";
import "./styles/tokens.css";
import "./styles/layout.css";
import "./styles/rail.css";
import "./styles/components.css";
import "./styles/quota.css";
import "./updates/updates.css";
import "./styles/dashboard.css";
import "./styles/composer-extras.css";
import "./overview/overview.css";
import "./styles/ide-extras.css";
import "./styles/markdown.css";
import "./chat/segment.css";
import "./styles/busy.css";
import "./styles/settings.css";
import "./sidebar/archive.css";
import "./kanboard/kanboard.css";

const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
