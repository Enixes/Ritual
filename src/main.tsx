import { createRoot } from "react-dom/client";
const root = createRoot(document.getElementById("root")!);
const params = new URLSearchParams(location.search);
if (
  params.has("quick") ||
  params.has("writing") ||
  (/Mac/.test(navigator.platform) &&
    !params.has("overlay") &&
    !params.has("toast"))
) {
  import("./writing/Writing").then(({ Writing }) =>
    root.render(<Writing quick={params.has("quick")} />),
  );
} else {
  Promise.all([import("./App"), import("./style.css")]).then(
    ([{ App, CaptureToast, SearchOverlay }]) =>
      root.render(
        params.has("toast") ? (
          <CaptureToast />
        ) : params.has("overlay") ? (
          <SearchOverlay />
        ) : (
          <App />
        ),
      ),
  );
}
