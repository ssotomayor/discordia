import { AGENT_CHAT, AGENT_THINKING } from "@/lib/showcase";
import { MessageView, Typing } from "./MessageView";

export default function AgentChat() {
  return (
    <div
      className="agent-chat"
      role="img"
      aria-label="Juniper asks Pip for a riddle about trolls for raid night, Pip answers with one, and Fennel guesses a mountain."
    >
      {AGENT_CHAT.map((m) => (
        <MessageView key={`${m.who}${m.at}`} m={m} />
      ))}
      <Typing text={AGENT_THINKING} />
    </div>
  );
}
