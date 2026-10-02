import React from "react";
import { createRoot } from "react-dom/client";
import { App, CaptureToast, SearchOverlay } from "./App";
import "./style.css";
createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {new URLSearchParams(location.search).has("toast") ? (
      <CaptureToast />
    ) : new URLSearchParams(location.search).has("overlay") ? (
      <SearchOverlay />
    ) : (
      <App />
    )}
  </React.StrictMode>,
);
