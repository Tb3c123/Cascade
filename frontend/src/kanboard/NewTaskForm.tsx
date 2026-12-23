import type { FormEvent } from "react";
import type { KanboardColumn } from "../api/types";
import { kb } from "./text";

interface Props {
  columns: KanboardColumn[];
  busy: boolean;
  onCreate: (input: { title: string; description: string; column_id: number }, done: () => void) => void;
}

export function NewTaskForm({ columns, busy, onCreate }: Props) {
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = event.currentTarget;
    const data = new FormData(form);
    const read = (name: string) => String(data.get(name) ?? "").trim();
    if (!read("title")) return;
    onCreate({ title: read("title"), description: read("description"), column_id: Number(read("column")) }, () => form.reset());
  };
  return (
    <form className="kbv-row kbv-new" onSubmit={submit}>
      <input name="title" required aria-label={kb.cardTitle} placeholder={kb.cardTitle} />
      <textarea name="description" aria-label={kb.cardDesc} placeholder={kb.cardDesc} rows={2} />
      <select name="column" aria-label={kb.column}>{columns.map((c) => <option key={c.id} value={c.id}>{c.title}</option>)}</select>
      <button type="submit" className="btn primary" aria-busy={busy} disabled={busy}>{kb.create}</button>
    </form>
  );
}
