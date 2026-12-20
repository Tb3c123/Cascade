import { useState } from "react";
import "./note.css";
import { reviewVi as t } from "./text";
import type { ReviewNote } from "./useReviewNotes";

export function NoteEditor(p: { initial?: string; label: string; onSave: (body: string) => void; onCancel: () => void }) {
  const [body, setBody] = useState(p.initial ?? "");
  const save = () => body.trim() && p.onSave(body.trim());
  return (
    <div className="rv-note editing">
      <div className="rv-note-head">{p.label}</div>
      <textarea autoFocus rows={3} value={body} placeholder={t.notePlaceholder} onChange={(e) => setBody(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) save();
          if (e.key === "Escape") p.onCancel();
        }} />
      <div className="rv-note-actions">
        <button type="button" className="btn sm ghost" onClick={p.onCancel}>{t.cancel}</button>
        <button type="button" className="btn sm primary" disabled={!body.trim()} onClick={save}>{t.save}</button>
      </div>
    </div>
  );
}

export interface NoteCardProps {
  note: ReviewNote;
  onUpdate: (patch: Partial<ReviewNote>) => void;
  onRemove: () => void;
}

export function NoteCard({ note, onUpdate, onRemove }: NoteCardProps) {
  const [editing, setEditing] = useState(false);
  if (editing) {
    return <NoteEditor initial={note.body} label={note.label} onCancel={() => setEditing(false)}
      onSave={(body) => { onUpdate({ body, sent: false }); setEditing(false); }} />;
  }
  return (
    <div className={`rv-note${note.resolved ? " resolved" : ""}`}>
      <div className="rv-note-head">
        <span>{note.label}</span>
        {note.sent && !note.resolved && <span className="ov-badge">{t.sent}</span>}
      </div>
      <p className="rv-note-body">{note.body}</p>
      <div className="rv-note-actions">
        <button type="button" className="btn sm ghost" onClick={() => onUpdate({ resolved: !note.resolved })}>
          {note.resolved ? t.reopen : t.resolve}
        </button>
        <button type="button" className="btn sm ghost" onClick={() => setEditing(true)}>{t.edit}</button>
        <button type="button" className="btn sm ghost" onClick={onRemove}>{t.remove}</button>
      </div>
    </div>
  );
}
