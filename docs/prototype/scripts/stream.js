/* OmniChat — Giả lập SSE streaming và nút Dừng cho Prototype. */
(function () {
  const D = OC.data;
  const R = OC.r;
  const $ = (s) => document.querySelector(s);
  const $$ = (s) => Array.from(document.querySelectorAll(s));

  function canSend() {
    $("#send-btn").disabled = !$("#prompt").value.trim() && !$("#attach-list").children.length;
  }

  function finishStream(S, stopped) {
    if (!S.timer) return;
    clearInterval(S.timer);
    S.timer = null;
    S.streamP.classList.remove("cursor");
    if (stopped) {
      S.streamP.insertAdjacentHTML("afterend", '<p class="stopped">Đã dừng bởi bạn.</p>');
    }
    $("#send-btn").hidden = false;
    $("#stop-btn").hidden = true;
    canSend();
  }

  function send(S, e) {
    e.preventDefault();
    const text = $("#prompt").value.trim();
    const files = $$("#attach-list .att > span").map((s) => s.textContent);
    if ((!text && !files.length) || S.timer) return;
    const user = (text + (files.length ? "\nĐính kèm: " + files.join(", ") : "")).trim();
    const time = new Date().toTimeString().slice(0, 5);
    const ai = {
      role: "ai", cli: S.cli, model: $("#model-select").value,
      effort: S.effort, time, parts: [{ type: "text", text: "" }]
    };
    $("#messages").insertAdjacentHTML("beforeend", R.message({ role: "user", text: user }) + R.message(ai));
    $("#prompt").value = "";
    $("#attach-list").innerHTML = "";
    $("#send-btn").hidden = true;
    $("#stop-btn").hidden = false;
    S.streamP = $("#messages .msg-ai:last-child p");
    S.streamP.classList.add("cursor");
    const words = D.streamReply.split(" ");
    let i = 0;
    S.timer = setInterval(() => {
      S.streamP.textContent += (i ? " " : "") + words[i++];
      $("#chat").scrollTop = $("#chat").scrollHeight;
      if (i >= words.length) finishStream(S, false);
    }, 70);
  }

  OC.stream = { canSend, finishStream, send };
})();
