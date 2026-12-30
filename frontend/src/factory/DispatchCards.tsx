import { FactoryPill } from "./FactoryPill";
import { fx } from "./text";
import { useDispatchCards } from "./useDispatchCards";
import "./factoryDispatch.css";

/** Thẻ trạng thái ngược trong phòng Trao đổi; phòng chưa điều lệnh gì thì không hiện. */
export function DispatchCards({ threadId, busy, onOpen }: { threadId: string | null; busy: boolean; onOpen: (id: string) => void }) {
  const { cards, failed, reload } = useDispatchCards(threadId, busy);
  if (!cards.length && !failed) return null;
  return (
    <section className="fx-cards" aria-label={fx.cards}>
      <header><b>{fx.cards}</b><small>{fx.zeroToken}</small></header>
      {failed && (
        <div className="fx-card" role="alert">
          <span className="fx-card-text">{fx.cardsFailed}</span>
          <button type="button" className="fx-card-open" onClick={() => void reload()}>{fx.retry}</button>
        </div>
      )}
      <ul>
        {cards.map((c) => (
          <li key={c.session_id} className="fx-card">
            <div className="fx-card-text">
              <div className="fx-card-title"><span>{c.title}</span><FactoryPill badge={c} /></div>
              {c.goal && <p title={c.goal}>{c.goal}</p>}
            </div>
            <button type="button" className="fx-card-open" onClick={() => onOpen(c.target_thread_id)}aria-label={`${fx.openFactory}: ${c.title}`}>{fx.openFactory}</button>
          </li>
        ))}
      </ul>
    </section>
  );
}
