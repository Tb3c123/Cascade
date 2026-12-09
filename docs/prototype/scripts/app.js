/* OmniChat — Tương tác Prototype: theme, 2FA, drawer, lọc thread, composer. */
(function () {
  const D = OC.data;
  const R = OC.r;
  const ST = OC.stream;
  const $ = (s) => document.querySelector(s);
  const $$ = (s) => Array.from(document.querySelectorAll(s));
  const S = { thread: "t1", wsFilter: "all", query: "", ws: "omnichat", cli: "codex", mode: "auto", effort: "medium", pop: "" };

  function flip(el, attr) {
    const on = el.getAttribute(attr) !== "true";
    el.setAttribute(attr, String(on));
    return on;
  }
  function radio(group, btn) {
    $$(group + " [role=radio]").forEach((b) => b.setAttribute("aria-checked", String(b === btn)));
  }
  function refreshThreads() {
    const q = S.query.trim().toLowerCase();
    const match = (t) => (S.wsFilter === "all" || t.ws === S.wsFilter) && t.title.toLowerCase().includes(q);
    R.threads(D.threads.filter(match), S.thread);
  }
  function syncModeTips() {
    $$("#mode-toggle [data-mode]").forEach((b) => {
      const m = D.modes[b.dataset.mode];
      b.title = `${S.cli} ${m.flags[S.cli]}`;
    });
  }
  function setMode(mode) {
    S.mode = mode;
    radio("#mode-toggle", $(`[data-mode="${mode}"]`));
    $("#ws-badge").innerHTML = `${R.esc(R.wsName(S.ws))} · ${R.permBadge(mode, S.cli)}`;
    syncModeTips();
  }
  function setWs(id) {
    S.ws = id;
    $("#ws-select").value = id;
    setMode(D.workspaces.find((w) => w.id === id).mode);
  }
  function setCli(k) {
    S.cli = k;
    $("#cli-select").value = k;
    R.cliControls(k);
    $("#ws-badge").innerHTML = `${R.esc(R.wsName(S.ws))} · ${R.permBadge(S.mode, k)}`;
    syncModeTips();
  }
  function toggleDrawer(open) {
    $("#sidebar").classList.toggle("open", open);
    $("#scrim").hidden = !open;
    $("#mobile-menu-btn").setAttribute("aria-expanded", String(open));
  }
  function openThread(id) {
    ST.finishStream(S, true);
    const t = D.threads.find((x) => x.id === id);
    S.thread = id;
    $("#thread-title").textContent = t.title;
    R.messages(D.messages[id] || D.fallback(t));
    setWs(t.ws);
    setCli(t.cli);
    refreshThreads();
    toggleDrawer(false);
    $("#chat").scrollTop = $("#chat").scrollHeight;
  }
  function showPop(k) {
    S.pop = S.pop === k ? "" : k;
    R.quotaBar(S.pop);
    if (S.pop) R.quotaPop(k);
    $("#quota-pop").hidden = !S.pop;
  }
  function setTheme(t) {
    document.documentElement.dataset.theme = t;
    localStorage.setItem("oc-theme", t);
    $("#theme-toggle").innerHTML = R.icon(t === "light" ? "moon" : "sun");
    $('meta[name="theme-color"]').content = t === "light" ? "#F4F3F0" : "#17171A";
  }
  function verify() {
    if (R.otpVerify()) setTimeout(() => { $("#auth-modal").hidden = true; }, 900);
  }

  R.hydrateIcons();
  R.selects();
  setTheme(localStorage.getItem("oc-theme") || "dark");
  R.wsChips(S.wsFilter);
  R.quotaBar("");
  openThread(S.thread);

  const CLICKS = [
    ["#theme-toggle", () => setTheme(document.documentElement.dataset.theme === "light" ? "dark" : "light")],
    ["#open-auth-preview", () => R.auth(1)],
    ["#mobile-menu-btn", () => toggleDrawer(!$("#sidebar").classList.contains("open"))],
    ["#scrim", () => toggleDrawer(false)],
    [".chip[data-ws]", (b) => { R.wsChips(S.wsFilter = b.dataset.ws); refreshThreads(); }],
    [".thread", (b) => openThread(b.dataset.id)],
    ["[data-mode]", (b) => setMode(b.dataset.mode)],
    ["[data-effort]", (b) => { radio("#effort", b); S.effort = b.dataset.effort; }],
    ["#failover", (b) => flip(b, "aria-checked")],
    ["#attach-btn", () => $("#file-input").click()],
    [".att-x", (b) => { b.parentElement.remove(); ST.canSend(); }],
    ["#stop-btn", () => ST.finishStream(S, true)],
    [".q-chip", (b) => showPop(b.dataset.cli)],
    [".tool-log-toggle", (b) => { b.nextElementSibling.hidden = !flip(b, "aria-expanded"); }],
    [".copy-btn", R.copyCode],
    ["[data-close]", () => { $("#auth-modal").hidden = true; }],
    ["#auth-next", () => R.auth(2)],
    ["#auth-verify", verify]
  ];
  document.addEventListener("click", (e) => {
    if (e.target.id === "auth-modal") e.target.hidden = true;
    if (S.pop && !e.target.closest(".q-chip, #quota-pop")) showPop(S.pop);
    CLICKS.forEach(([sel, fn]) => e.target.closest(sel) && fn(e.target.closest(sel)));
  });
  const on = (sel, ev, fn) => $(sel).addEventListener(ev, fn);
  on("#thread-search", "input", (e) => { S.query = e.target.value; refreshThreads(); });
  on("#ws-select", "change", (e) => setWs(e.target.value));
  on("#cli-select", "change", (e) => setCli(e.target.value));
  on("#file-input", "change", (e) => {
    R.attachChips(Array.from(e.target.files));
    e.target.value = "";
    ST.canSend();
  });
  on("#prompt", "input", ST.canSend);
  on("#prompt", "keydown", (e) => e.key === "Enter" && !e.shiftKey && !e.isComposing && ST.send(S, e));
  on("#composer", "submit", (e) => ST.send(S, e));
  on("#auth-modal", "input", (e) => e.target.closest("#otp") && R.otpInput(e));
  on("#auth-modal", "keydown", (e) => R.otpKey(e) && verify());
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") return;
    $("#auth-modal").hidden = true;
    toggleDrawer(false);
    if (S.pop) showPop(S.pop);
  });
})();
