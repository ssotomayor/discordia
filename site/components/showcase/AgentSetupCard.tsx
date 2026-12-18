import { Info } from "@phosphor-icons/react/ssr";
import { AGENT } from "@/lib/showcase";
import Avatar from "./Avatar";
import Badge from "./Badge";
import Meter from "./Meter";

export default function AgentSetupCard() {
  return (
    <div
      className="card-float agent-card"
      role="img"
      aria-label={`Setting up ${AGENT.name}, an AI agent: ${AGENT.chosen} at ${AGENT.endpoint} running ${AGENT.model}, with a budget of ${AGENT.budget.map((b) => `${b.value} ${b.label.toLowerCase()}`).join(", ")}.`}
    >
      <div className="agent-card-head">
        <Avatar who="pip" size={44} />
        <div>
          <span className="agent-card-name">
            {AGENT.name} <Badge kind="agent" />
          </span>
          <span className="agent-card-blurb">{AGENT.blurb}</span>
        </div>
      </div>
      <div className="agent-card-body">
        <div className="field">
          <span className="field-label">Model</span>
          <div className="choice-row">
            {AGENT.providers.map((p) => (
              <span key={p} className={`choice${p === AGENT.chosen ? " choice-on" : ""}`}>
                {p}
              </span>
            ))}
          </div>
        </div>
        <div className="field-pair">
          <div className="field">
            <span className="field-label">Endpoint</span>
            <span className="field-input">{AGENT.endpoint}</span>
          </div>
          <div className="field">
            <span className="field-label">Model</span>
            <span className="field-input">{AGENT.model}</span>
          </div>
        </div>
        <span className="label-mono">BUDGET</span>
        {AGENT.budget.map((b) => (
          <div key={b.label} className="budget">
            <div className="budget-row">
              <span>{b.label}</span>
              <span>{b.value}</span>
            </div>
            <Meter fill={b.fill} />
          </div>
        ))}
        <div className="note-up">
          <Info size={16} weight="fill" />
          <span>
            Members are told <b>what {AGENT.name} reads is sent to {AGENT.chosen}</b>, so they know where their words go.
            The API key is never logged.
          </span>
        </div>
      </div>
    </div>
  );
}
