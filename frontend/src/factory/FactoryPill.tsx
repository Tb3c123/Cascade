import { badgeLabel } from "./badge";
import type { ThreadFactoryBadge } from "./dispatchTypes";
import "./factoryDispatch.css";

export const FactoryPill = ({ badge }: { badge: ThreadFactoryBadge }) =>
  <span className="fx-pill" data-status={badge.status}>{badgeLabel(badge)}</span>;
