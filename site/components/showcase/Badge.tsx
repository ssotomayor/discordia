export default function Badge({ kind }: { kind: "bot" | "agent" }) {
  return <span className={`tag tag-${kind}`}>{kind === "bot" ? "BOT" : "AGENT"}</span>;
}
