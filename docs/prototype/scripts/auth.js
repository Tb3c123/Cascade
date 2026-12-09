/* OmniChat — Modal Đăng nhập + xác thực TOTP 2FA 6 số cho Prototype. */
(function () {
  const D = OC.data;
  const $ = (s) => document.querySelector(s);
  const $$ = (s) => Array.from(document.querySelectorAll(s));

  function open(step) {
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
    clearInterval(open.timer);
    open.timer = setInterval(tick, 1000);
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

  OC.auth = { open, otpInput, otpVerify, otpKey };
})();
