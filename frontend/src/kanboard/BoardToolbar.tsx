import type { BoardFilter } from "./filters";
import { kb } from "./text";

const FILTERS: BoardFilter[] = ["all", "noRelease", "factory"];

interface Props {
  query: string;
  filter: BoardFilter;
  onQuery: (query: string) => void;
  onFilter: (filter: BoardFilter) => void;
}

export function BoardToolbar({ query, filter, onQuery, onFilter }: Props) {
  return (
    <div className="kbv-tools">
      <input type="search" aria-label={kb.search} placeholder={kb.search} value={query} onChange={(e) => onQuery(e.target.value)} />
      {FILTERS.map((f) => (
        <button key={f} type="button" className="kbv-filter" aria-pressed={filter === f} onClick={() => onFilter(f)}>{kb.filters[f]}</button>
      ))}
    </div>
  );
}
