import { Fragment } from "react";
import { PEOPLE, type Message, type Part } from "@/lib/showcase";
import Avatar from "./Avatar";
import Badge from "./Badge";

function Text({ parts }: { parts: Part[] }) {
  return parts.map((part, i) => {
    if (typeof part !== "string") {
      return "mention" in part ? (
        <span key={i} className="mention">
          @{part.mention}
        </span>
      ) : (
        <b key={i}>{part.bold}</b>
      );
    }
    const lines = part.split("\n");
    return (
      <Fragment key={i}>
        {lines.map((line, j) => (
          <Fragment key={j}>
            {j > 0 ? <br /> : null}
            {line}
          </Fragment>
        ))}
      </Fragment>
    );
  });
}

export function MessageView({ m }: { m: Message }) {
  const p = PEOPLE[m.who];
  return (
    <div className="msg">
      <Avatar who={m.who} size={38} />
      <div className="msg-main">
        <div className="msg-head">
          <span className="msg-name" style={{ color: p.color }}>
            {p.name}
          </span>
          {p.kind ? <Badge kind={p.kind} /> : null}
          <span className="msg-at">{m.at}</span>
        </div>
        <div className="msg-body">
          <Text parts={m.body} />
          {m.report ? (
            <div className="report">
              <div className="report-head">
                <span className="report-title">{m.report.title}</span>
                <span className="report-status">{m.report.status}</span>
              </div>
              <table>
                <thead>
                  <tr>
                    <th>GNOME</th>
                    <th>SCORE</th>
                    <th>TROLLS</th>
                    <th>NAPS</th>
                  </tr>
                </thead>
                <tbody>
                  {m.report.rows.map((r) => (
                    <tr key={r.who}>
                      <td>
                        <Avatar who={r.who} size={20} />
                        <span>{PEOPLE[r.who].name}</span>
                      </td>
                      <td>{r.score}</td>
                      <td>{r.trolls}</td>
                      <td>{r.naps}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <div className="report-file">{m.report.file}</div>
            </div>
          ) : null}
          {m.reactions ? (
            <div className="reactions">
              {m.reactions.map((r) => (
                <span key={r.emoji} className={`reaction${r.mine ? " reaction-mine" : ""}`}>
                  {r.emoji} {r.count}
                </span>
              ))}
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}

export function Typing({ text }: { text: string }) {
  return (
    <div className="typing">
      <span className="hats" aria-hidden="true">
        <i />
        <i />
        <i />
      </span>
      {text}
    </div>
  );
}
