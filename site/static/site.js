// The two things on the site that need a script: the accent, and Copy on code blocks.
// Without it the pages read the same, in ink blue and with no Copy button.

const key = "russmd.accent";

function setAccent(id) {
  if (id === "ink-blue") delete document.documentElement.dataset.accent;
  else document.documentElement.dataset.accent = id;
  for (const b of document.querySelectorAll(".notebooks button")) {
    b.setAttribute("aria-pressed", String(b.dataset.accent === id));
  }
  const icon = document.querySelector(".app-icon");
  if (icon) {
    icon.querySelector("source").srcset = `/icons/${id}-dark.svg`;
    icon.querySelector("img").src = `/icons/${id}-default.svg`;
  }
}

try {
  const saved = localStorage.getItem(key);
  if (saved) document.documentElement.dataset.accent = saved === "ink-blue" ? "" : saved;
} catch {}

document.addEventListener("DOMContentLoaded", () => {
  let saved = "ink-blue";
  try { saved = localStorage.getItem(key) || saved; } catch {}
  setAccent(saved);

  for (const b of document.querySelectorAll(".notebooks button")) {
    b.addEventListener("click", () => {
      setAccent(b.dataset.accent);
      try { localStorage.setItem(key, b.dataset.accent); } catch {}
    });
  }

  for (const block of document.querySelectorAll(".code")) {
    const code = block.querySelector("code");
    const button = document.createElement("button");
    button.type = "button";
    button.className = "copy";
    button.textContent = "Copy";
    button.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(code.textContent.trim());
        button.textContent = "Copied";
      } catch {
        button.textContent = "Select and copy";
      }
      setTimeout(() => { button.textContent = "Copy"; }, 1600);
    });
    const bar = block.querySelector(".bar");
    const shown = bar && getComputedStyle(bar).display !== "none";
    (shown ? bar : block.querySelector("pre")).append(button);
  }
});
