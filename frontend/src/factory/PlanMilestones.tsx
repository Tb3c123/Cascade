import { fx } from "./text";
import type { FactoryPlan } from "./types";
import "./factoryPlan.css";

/** Dải mục tiêu cố định: Goal và các mốc theo thứ tự, bấm mốc để xem tiêu chí và kết quả. */
export function PlanMilestones({ plan }: { plan: FactoryPlan }) {
  const locked = !!plan.locked_at;
  return (
    <section className="fx-plan" aria-label={fx.goalTitle}>
      <header>
        <h3><span aria-hidden="true">🔒 </span>{fx.goalTitle}</h3>
        <span className="fx-lock" data-locked={locked}>{locked ? fx.locked : fx.unlocked}</span>
        {plan.plan_path && <code title={plan.plan_path}>{plan.plan_path}</code>}
      </header>
      <p className="fx-goal">{plan.goal}</p>
      <ol aria-label={fx.milestones}>
        {plan.milestones.map((m, i) => {
          const [icon, label] = fx.milestone[m.status] ?? fx.milestone.pending;
          return (
            <li key={m.id} data-status={m.status}>
              <details>
                <summary>
                  <span className="fx-mhead">{icon} M{i + 1} · {label} · {fx.stage[m.stage]}</span>
                  <span className="fx-mtitle">{m.title}</span>
                </summary>
                <dl>
                  <dt>{fx.acceptance}</dt><dd>{m.acceptance}</dd>
                  {m.status === "done" && m.summary && <><dt>{fx.result}</dt><dd>{m.summary}</dd></>}
                </dl>
              </details>
            </li>
          );
        })}
      </ol>
    </section>
  );
}
