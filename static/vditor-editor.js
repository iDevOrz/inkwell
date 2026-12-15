window.mountInkwellEditor = (root, ready) => {
  const form = root.closest("form");
  const textarea = form.querySelector("#body-input");
  const csrf = form.querySelector('input[name="_csrf"]')?.value;
  const isDark = document.documentElement.classList.contains("dark");
  // Both panes need room for a readable line of Markdown.
  const previewMode = () => root.clientWidth >= 760 ? "both" : "editor";
  let active = true;
  let initialized = false;
  const observer = new ResizeObserver(() => {
    if (active && initialized) vditor.setPreviewMode(previewMode());
  });

  const vditor = new window.Vditor(root, {
    cdn: "/static/vditor",
    lang: "zh_CN",
    icon: "ant",
    theme: isDark ? "dark" : "classic",
    mode: "sv",
    height: "var(--editor-height, clamp(22rem, 65svh, 56rem))",
    minHeight: 300,
    value: textarea.value,
    cache: { enable: false },
    outline: { enable: false, position: "left" },
    toolbarConfig: { pin: true },
    toolbar: [
      "headings",
      "bold",
      "italic",
      "strike",
      "link",
      "|",
      "list",
      "ordered-list",
      "check",
      "|",
      "quote",
      "line",
      "code",
      "inline-code",
      "|",
      "upload",
      "table",
      "|",
      "undo",
      "redo",
      "|",
      "fullscreen",
      "outline",
      "preview",
    ],
    preview: {
      url: "/admin/vditor/preview",
      delay: 300,
      mode: previewMode(),
      maxWidth: 800,
      actions: [],
      hljs: { enable: false },
      theme: {
        current: isDark ? "dark" : "light",
        path: "/static/vditor/dist/css/content-theme",
      },
      parse(element) {
        if (typeof window.renderMermaid === "function") {
          window.renderMermaid(element);
        }
      },
    },
    upload: {
      url: "/admin/vditor/upload",
      fieldName: "file",
      multiple: true,
      max: 10 * 1024 * 1024,
      accept:
        "image/*,application/pdf,text/plain,text/markdown,application/zip",
      headers: csrf ? { "X-CSRF-Token": csrf } : {},
    },
    input() {
      if (active && initialized) textarea.value = vditor.getValue();
    },
    after() {
      if (!active) return;
      initialized = true;
      observer.observe(root);
      ready();
    },
  });
  function theme(event) {
    if (!initialized) return;
    const dark = event.detail.resolved === "dark";
    vditor.setTheme(dark ? "dark" : "classic", dark ? "dark" : "light");
  }
  function sync() {
    if (initialized) textarea.value = vditor.getValue();
  }
  window.__vditor = vditor;
  document.addEventListener("themechange", theme);
  form.addEventListener("submit", sync);
  return () => {
    active = false;
    observer.disconnect();
    document.removeEventListener("themechange", theme);
    form.removeEventListener("submit", sync);
    if (window.__vditor === vditor) delete window.__vditor;
    if (initialized) vditor.destroy();
  };
};

// Server-rendered Rust pages have no React lifecycle.
(() => {
  const root = document.querySelector("#vditor:not([data-managed])");
  if (!root) return;
  const textarea = root.closest("form").querySelector("#body-input");
  const fallback = () => {
    root.style.display = "none";
    textarea.hidden = false;
  };
  if (!window.Vditor) return fallback();
  root.style.visibility = "hidden";
  try {
    let timer;
    const dispose = window.mountInkwellEditor(root, () => {
      clearTimeout(timer);
      root.style.visibility = "";
    });
    timer = setTimeout(() => {
      dispose();
      fallback();
    }, 12000);
  } catch {
    fallback();
  }
})();
