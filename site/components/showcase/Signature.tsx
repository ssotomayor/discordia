export default function Signature({ colors, thin }: { colors: string[]; thin?: boolean }) {
  return (
    <span className={`signature${thin ? " signature-thin" : ""}`}>
      {colors.map((c, i) => (
        <span key={i} style={{ backgroundColor: c }} />
      ))}
    </span>
  );
}
