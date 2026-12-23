import { type FormEvent, useEffect, useState } from "react";
import { addKanboardComment, getKanboardComments } from "../api/integrations/kanboard";
import type { KanboardComment } from "../api/types";
import { useBusy } from "../shared/busy/useBusy";
import { errorText, kb } from "./text";

/** Bình luận của một thẻ; đặt `key={taskId}` ở nơi dùng. */
export function TaskComments({ taskId }: { taskId: number }) {
  const [items, setItems] = useState<KanboardComment[]>([]);
  const [error, setError] = useState("");
  const [busy, task] = useBusy();
  useEffect(() => {
    let alive = true;
    getKanboardComments(taskId).then(
      (list) => { if (alive) setItems(list); },
      (failure) => { if (alive) setError(errorText(failure)); },
    );
    return () => { alive = false; };
  }, [taskId]);
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = event.currentTarget;
    const text = String(new FormData(form).get("comment") ?? "").trim();
    if (!text) return;
    void task("send", async () => {
      setError("");
      try {
        await addKanboardComment(taskId, text);
        form.reset();
        setItems(await getKanboardComments(taskId));
      } catch (failure) { setError(errorText(failure)); }
    });
  };
  return (
    <section className="kbv-sec">
      <h3>{kb.comments}</h3>
      {error && <p role="alert">{error}</p>}
      {items.length === 0 && !error && <p className="kbv-muted">{kb.noComment}</p>}
      {items.map((c) => <div key={c.id} className="kbv-comment">{c.username && <strong>{c.username} </strong>}{c.comment}</div>)}
      <form className="kbv-row" onSubmit={submit}>
        <input name="comment" required aria-label={kb.newComment} placeholder={kb.newComment} />
        <button type="submit" className="btn" aria-busy={busy === "send"} disabled={!!busy}>{kb.send}</button>
      </form>
    </section>
  );
}
