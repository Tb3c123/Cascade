/* OmniChat — Render các khối UI từ OC.data (thuần DOM, không framework). */
(function () {
  const D = OC.data;
  const $ = (s) => document.querySelector(s);
  const $$ = (s) => Array.from(document.querySelectorAll(s));
  const icon = (n, cls = "") => `<svg class="i ${cls}" aria-hidden="true"><use href="#i-${n}"/></svg>`;
  const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
  const inline = (s) => esc(s).replace(/`([^`]+)`/g, "<code>$1</code>");
  const level = (p) => (p >= 90 ? "danger" : p >= 70 ? "warn" : "ok");
  const wsName = (id) => (D.workspaces.find((w) => w.id === id) || {}).name || id;
  const meter = (p) => `<span class="meter"><i style="width:${p}%"></i></span>`;

  function hydrateIcons() {
    $$("[data-icon]").forEach((el) => { el.outerHTML = icon(el.dataset.icon); });
  }
  function selects() {
    $("#ws-select").innerHTML = D.workspaces.map((w) => `<option value="${w.id}">${esc(w.name)}</option>`).join("");
    $("#cli-select").innerHTML = Object.keys(D.clis).map((k) => `<option value="${k}">${k}</option>`).join("");
  }
  function cliControls(k) {
    $("#cli-select").value = k;
    $("#cli-dot").parentElement.className = "ctl c-" + k;
    $("#model-select").innerHTML = D.clis[k].models.map((m) => `<option>${m}</option>`).join("");
    $("#prompt").placeholder = `Nhắn cho ${k}… (Enter để gửi, Shift+Enter xuống dòng)`;
  }
  function attachChips(files) {
    const chips = files.map((f) => `<span class="att">${icon("clip")}<span>${esc(f.name)}</span>`
      + `<button type="button" class="att-x" aria-label="Bỏ tệp">${icon("x")}</button></span>`);
    $("#attach-list").insertAdjacentHTML("beforeend", chips.join(""));
  }
  function permBadge(mode, cli) {
    const m = D.modes[mode] || D.modes.auto;
    const flag = `${cli} ${m.flags[cli] || ""}`.trim();
    return `<span class="perm m-${mode}" title="${esc(flag)}">${icon(m.icon)}${m.label}</span>`;
  }
  function wsChips(active) {
    const all = [{ id: "all", name: "Tất cả" }].concat(D.workspaces);
    $("#ws-chips").innerHTML = all.map((w) => `<button type="button" class="chip" role="tab" data-ws="${w.id}" `
      + `aria-selected="${w.id === active}">${esc(w.name)}</button>`).join("");
  }
  function threads(list, current) {
    $("#thread-list").innerHTML = list.length ? list.map((t) => `<button type="button" class="thread c-${t.cli}" `
      + `data-id="${t.id}" aria-current="${t.id === current}"><span class="dot"></span><span class="thread-txt">`
      + `<b>${esc(t.title)}</b><small>${esc(wsName(t.ws))} · <span class="num">${t.time}</span></small></span>`
      + `</button>`).join("") : '<p class="empty">Không tìm thấy cuộc trò chuyện phù hợp.</p>';
  }
  function quotaBar(open) {
    $("#quota-bar").innerHTML = Object.keys(D.clis).map((k) => {
      const q = D.quota[k];
      const v = q.cooldown ? `${icon("clock")}<span class="q-pct num">${q.cooldown}</span>` : `<span class="q-pct num">${q.h5}%</span>`;
      return `<button type="button" class="q-chip c-${k} s-${q.cooldown ? "danger" : level(q.h5)}" data-cli="${k}" `
        + `aria-expanded="${open === k}" aria-label="Hạn mức ${k}: ${q.h5}% trong 5 giờ">`
        + `<span class="dot"></span><span class="q-name">${k}</span>${meter(q.h5)}${v}</button>`;
    }).join("");
  }
  function quotaPop(k) {
    const q = D.quota[k];
    const row = (l, p, n) => `<div class="pop-row s-${level(p)}"><span>${l}</span>`
      + `<span class="q-pct num">${p}%</span>${meter(p)}<small class="num">${n}</small></div>`;
    $("#quota-pop").innerHTML = `<div class="pop-head c-${k}"><span class="avatar">${D.clis[k].letter}</span>${k}</div>`
      + `${row("Hạn mức 5 giờ", q.h5, "Đặt lại lúc " + q.reset5h)}`
      + `${row("Hạn mức Tuần", q.week, "Đặt lại " + q.resetWeek)}`
      + `<div class="pop-row"><span>Chi phí hôm nay</span><span class="num">${q.costDay}</span>`
      + `<small class="num">Tháng này: ${q.costMonth}</small></div>`
      + `<div class="pop-row"><span>Cooldown</span><span class="num tc ${q.cooldown ? "s-danger" : "s-ok"}">`
      + `${q.cooldown ? "Còn " + q.cooldown : "Không"}</span></div>`;
  }
  function part(p) {
    if (p.type === "text") return `<p>${inline(p.text)}</p>`;
    if (p.type === "code") {
      return `<div class="code"><div class="code-head"><span>${p.lang.toUpperCase()}</span>`
        + `<button type="button" class="btn ghost copy-btn" aria-live="polite">${icon("copy")}<span>Sao chép</span>`
        + `</button></div><pre><code>${esc(p.code)}</code></pre></div>`;
    }
    const st = { ok: ["check", "s-ok"], warn: ["alert", "s-warn"], err: ["x", "s-danger"] };
    const items = p.items.map((it) => `<li><span class="tc ${st[it.st][1]}">${icon(st[it.st][0])}</span>`
      + `<span>${esc(it.name)} <span class="t-arg">${esc(it.arg)}</span></span><span class="num">${it.dur}</span></li>`).join("");
    return `<div class="tool-log"><button type="button" class="tool-log-toggle" aria-expanded="false">`
      + `${icon("chev", "chev")}${icon("bolt")}<span>${esc(p.summary)}</span></button><ol hidden>${items}</ol></div>`;
  }
  function message(m) {
    if (m.role === "user") return `<div class="msg-user">${esc(m.text)}</div>`;
    if (m.role === "switch") {
      return `<div class="switch-banner" role="status">${icon("bolt")}<span>Đã chuyển `
        + `<b class="c-${m.from}" style="color:var(--c)">${m.from}</b> → <b class="c-${m.to}" style="color:var(--c)">${m.to}</b>`
        + ` · ${esc(m.reason)}</span></div>`;
    }
    return `<article class="msg-ai c-${m.cli}"><div class="msg-head"><span class="avatar">${D.clis[m.cli].letter}</span>`
      + `<b>${m.cli}</b><span>${esc(m.model)} · ${D.efforts[m.effort]}</span><span class="num">${m.time}</span></div>`
      + `<div class="msg-body">${(m.parts || []).map(part).join("")}</div></article>`;
  }
  function messages(list) {
    $("#messages").innerHTML = list.map(message).join("");
  }
  function copyCode(btn) {
    const code = btn.closest(".code").querySelector("code").textContent;
    if (navigator.clipboard) navigator.clipboard.writeText(code).catch(() => {});
    btn.innerHTML = icon("check") + "<span>Đã chép</span>";
    setTimeout(() => { btn.innerHTML = icon("copy") + "<span>Sao chép</span>"; }, 1500);
  }
  function auth(step) {
    $("#auth-body").innerHTML = step === 1
      ? `<h2 id="auth-title">Đăng nhập OmniChat</h2><p>Phiên làm việc riêng của PO trên HomeNas.</p>`
        + `<label class="field">Email<input type="email" value="${D.auth.email}" autocomplete="username"></label>`
        + `<label class="field">Mật khẩu<input type="password" value="••••••••••" autocomplete="current-password"></label>`
        + `<button type="button" class="btn primary" id="auth-next">Tiếp tục</button>`
      : `<h2 id="auth-title">Xác thực 2 lớp</h2><p>Nhập mã 6 số từ ứng dụng Authenticator.</p>`
        + `<div class="otp" id="otp">${Array.from({ length: 6 }, (_, i) => `<input inputmode="numeric" maxlength="6" `
        + `aria-label="Chữ số ${i + 1}" autocomplete="${i ? "off" : "one-time-code"}">`).join("")}</div>`
        + `<div class="auth-msg num">Mã mới sau <span id="otp-left">${D.auth.period}</span> giây · mã thử: ${D.auth.demoCode}</div>`
        + `<div class="auth-msg" id="auth-msg" role="alert"></div>`
        + `<button type="button" class="btn primary" id="auth-verify">Xác nhận</button>`;
    $("#auth-modal").hidden = false;
    $("#auth-body input").focus();
    const tick = () => $("#otp-left") && ($("#otp-left").textContent = D.auth.period - (Math.floor(Date.now() / 1000) % D.auth.period));
    clearInterval(auth.timer);
    auth.timer = setInterval(tick, 1000);
  }
  function otpInput(e) {
    const box = $$("#otp input");
    const idx = box.indexOf(e.target);
    const digits = e.target.value.replace(/\D/g, "").slice(0, 6 - idx);
    e.target.value = "";
    digits.split("").forEach((d, j) => { box[idx + j].value = d; });
    if (digits) box[Math.min(idx + digits.length, 5)].focus();
    $("#otp").classList.remove("err");
  }
  function otpVerify() {
    const ok = $$("#otp input").map((x) => x.value).join("") === D.auth.demoCode;
    $("#otp").classList.toggle("err", !ok);
    $("#auth-msg").className = "auth-msg " + (ok ? "ok" : "err");
    $("#auth-msg").textContent = ok ? "Xác thực thành công. Đang vào OmniChat…" : "Mã không đúng, vui lòng thử lại.";
    return ok;
  }
  function otpKey(e) {
    const box = $$("#otp input");
    const i = box.indexOf(e.target);
    if (e.key === "Backspace" && i > 0 && !e.target.value) box[i - 1].focus();
    return e.key === "Enter" && i >= 0;
  }
  OC.r = {
    icon, esc, hydrateIcons, selects, cliControls, attachChips, permBadge, wsChips, threads, quotaBar,
    quotaPop, message, messages, copyCode, auth, otpInput, otpVerify, otpKey, wsName
  };
})();
